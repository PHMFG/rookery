#[allow(
    dead_code,
    unused_imports,
    reason = "each program uses only part of it"
)]
mod common;

use std::fs;
use std::io::{Cursor, ErrorKind, Write};
use std::ops::ControlFlow;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime};

use common::{
    CURRENT_VERSION, IDENTIFIER, NEW_VERSION, ReleaseUpload, Response, Workbench, create_app,
    key_pair, sign_with, snapshot,
};
use rookery_update::{
    Error, MANIFEST_NAME, SIGNATURE_NAME, Trigger, UpdateCheck, UpdateSettings, UpdateStage,
    Updater, describe, package,
};
use serde_json::json;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

const HOUR: Duration = Duration::from_secs(3600);

fn keep_going(_: UpdateStage) -> ControlFlow<()> {
    ControlFlow::Continue(())
}

fn check_on_launch(workbench: &Workbench) -> Result<UpdateCheck, Error> {
    workbench
        .updater()
        .find(Trigger::OnLaunch, SystemTime::now())
}

fn download_failure(workbench: &Workbench) -> Error {
    let before = snapshot(&workbench.app());
    let error = workbench
        .updater()
        .download(&workbench.release(), keep_going)
        .expect_err("the test published a bad package");
    assert_eq!(before, snapshot(&workbench.app()), "the old app changed");
    assert_eq!(names_beside_app(workbench), ["Example.app"]);
    error
}

fn names_beside_app(workbench: &Workbench) -> Vec<String> {
    let app = workbench.app();
    let folder = app.parent().expect("the app is in a folder");
    let mut names: Vec<_> = fs::read_dir(folder)
        .expect("the folder can be read")
        .map(|entry| entry.expect("the folder can be read").file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn sign_on_this_mac(app: &Path) {
    fs::copy("/usr/bin/true", app.join("Contents/MacOS/example"))
        .expect("the test program is copied");
    let output = Command::new("/usr/bin/codesign")
        .args(["--force", "--sign", "-"])
        .arg(app)
        .output()
        .expect("codesign exists on macOS");
    assert!(output.status.success(), "codesign did not sign");
}

enum ZipEntry<'a> {
    File(&'a str),
    Symlink(&'a str, &'a str),
}

fn zip_with(entries: &[ZipEntry<'_>]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for entry in entries {
        match entry {
            ZipEntry::File(name) => {
                zip.start_file(*name, options)
                    .expect("the name is accepted");
                zip.write_all(b"content").expect("the zip fits in memory");
            }
            ZipEntry::Symlink(name, target) => zip
                .add_symlink(*name, *target, options)
                .expect("the link is accepted"),
        }
    }
    zip.finish().expect("the zip finishes").into_inner()
}

#[test]
fn a_new_version_is_announced_with_its_release_notes() {
    let workbench = Workbench::new();
    workbench.publish_version(NEW_VERSION);
    let release = workbench.release();
    assert_eq!(release.version(), NEW_VERSION);
    assert_eq!(release.release_notes(), "Fixed blank thumbnails.");
    assert!(release.size() > 0);
}

#[test]
fn the_same_version_is_not_announced() {
    let workbench = Workbench::new();
    workbench.publish_version(CURRENT_VERSION);
    assert!(matches!(
        check_on_launch(&workbench),
        Ok(UpdateCheck::UpToDate)
    ));
}

#[test]
fn drafts_and_prereleases_are_not_announced() {
    let workbench = Workbench::new();
    let app = workbench.build_app(NEW_VERSION);
    workbench.publish(ReleaseUpload {
        draft: true,
        ..workbench.upload(&app, NEW_VERSION)
    });
    workbench.publish(ReleaseUpload {
        prerelease: true,
        ..workbench.upload(&app, NEW_VERSION)
    });
    workbench.publish_version("3.0.0-beta.1");
    assert!(matches!(
        check_on_launch(&workbench),
        Ok(UpdateCheck::UpToDate)
    ));
}

#[test]
fn no_internet_is_not_an_error_and_the_check_stays_pending() {
    let workbench = Workbench::new();
    let settings = UpdateSettings {
        url: "http://127.0.0.1:1",
        version: CURRENT_VERSION,
        key: &workbench.public_key(),
    };
    let updater = Updater::for_app(&workbench.app(), &settings, workbench.state_dir()).unwrap();
    for trigger in [Trigger::OnLaunch, Trigger::Scheduled, Trigger::Scheduled] {
        let check = updater.find(trigger, SystemTime::now());
        assert!(matches!(check, Ok(UpdateCheck::NoResponse)));
    }
}

#[test]
fn a_server_that_is_down_is_like_having_no_internet() {
    let workbench = Workbench::new();
    for code in [403, 429, 500, 503] {
        let response = Response::Status(code);
        workbench.server.set_response("/releases", response);
        assert!(matches!(
            check_on_launch(&workbench),
            Ok(UpdateCheck::NoResponse)
        ));
    }
}

#[test]
fn a_url_that_does_not_exist_is_recorded_as_an_error() {
    let workbench = Workbench::new();
    let response = Response::Status(404);
    workbench.server.set_response("/releases", response);
    let error = check_on_launch(&workbench).unwrap_err();
    assert!(matches!(error, Error::Rejected { code: 404 }));
}

#[test]
fn later_silences_it_until_the_next_day() {
    let workbench = Workbench::new();
    workbench.publish_version(NEW_VERSION);
    let updater = workbench.updater();
    let click = SystemTime::now();
    updater.postpone(click).unwrap();
    let requests = workbench.server.request_count();
    let same_day = updater.find(Trigger::OnLaunch, click);
    assert!(matches!(same_day, Ok(UpdateCheck::Postponed)));
    assert_eq!(workbench.server.request_count(), requests);
    let two_days_later = click + 48 * HOUR;
    let later = updater.find(Trigger::Scheduled, two_days_later);
    assert!(matches!(later, Ok(UpdateCheck::New(_))));
}

#[test]
fn with_the_app_open_it_checks_once_a_day() {
    let workbench = Workbench::new();
    let updater = workbench.updater();
    let start = SystemTime::now();
    let find = |trigger, offset| {
        let before = workbench.server.request_count();
        updater.find(trigger, start + offset).unwrap();
        workbench.server.request_count() - before
    };
    assert_eq!(find(Trigger::OnLaunch, Duration::ZERO), 1);
    assert_eq!(find(Trigger::Scheduled, HOUR), 0);
    assert_eq!(find(Trigger::Scheduled, 22 * HOUR), 0);
    assert_eq!(find(Trigger::Scheduled, 23 * HOUR), 1);
    assert_eq!(find(Trigger::Scheduled, 24 * HOUR), 0);
    assert_eq!(find(Trigger::OnLaunch, 24 * HOUR), 1);
}

#[test]
fn a_clock_that_went_backwards_does_not_stop_the_checks() {
    let workbench = Workbench::new();
    let updater = workbench.updater();
    let ahead = SystemTime::now() + 1000 * HOUR;
    updater.find(Trigger::OnLaunch, ahead).unwrap();
    let corrected = updater.find(Trigger::Scheduled, SystemTime::now());
    assert!(matches!(corrected, Ok(UpdateCheck::UpToDate)));
}

#[test]
fn a_corrupted_state_does_not_stop_the_check() {
    let workbench = Workbench::new();
    workbench.publish_version(NEW_VERSION);
    fs::create_dir_all(workbench.state_dir()).unwrap();
    fs::write(workbench.state_dir().join("atualizacao.json"), b"{\"proc").unwrap();
    assert_eq!(workbench.release().version(), NEW_VERSION);
}

#[test]
fn a_tampered_manifest_is_rejected() {
    let workbench = Workbench::new();
    let upload = workbench.upload(&workbench.build_app(NEW_VERSION), NEW_VERSION);
    let text = String::from_utf8(upload.manifest.clone()).unwrap();
    workbench.publish(ReleaseUpload {
        manifest: text.replace("thumbnails", "shortcuts").into_bytes(),
        ..upload
    });
    let error = check_on_launch(&workbench).unwrap_err();
    assert!(matches!(error, Error::InvalidSignature));
}

#[test]
fn a_signature_from_another_key_is_rejected() {
    let workbench = Workbench::new();
    let upload = workbench.upload(&workbench.build_app(NEW_VERSION), NEW_VERSION);
    workbench.publish(ReleaseUpload {
        signature: sign_with(&key_pair(), &upload.manifest),
        ..upload
    });
    let error = check_on_launch(&workbench).unwrap_err();
    assert!(matches!(error, Error::InvalidSignature));
}

#[test]
fn a_version_without_a_readable_signature_is_rejected() {
    let workbench = Workbench::new();
    let upload = workbench.upload(&workbench.build_app(NEW_VERSION), NEW_VERSION);
    workbench.publish(ReleaseUpload {
        signature: b"\xff\x00".to_vec(),
        ..upload
    });
    let error = check_on_launch(&workbench).unwrap_err();
    assert!(matches!(error, Error::InvalidSignature));
}

#[test]
fn an_old_version_signed_with_a_new_tag_is_rejected() {
    let workbench = Workbench::new();
    let old_upload = workbench.upload(&workbench.build_app("0.9.0"), "0.9.0");
    workbench.publish(ReleaseUpload {
        tag: format!("v{NEW_VERSION}"),
        ..old_upload
    });
    let error = check_on_launch(&workbench).unwrap_err();
    assert!(matches!(
        error,
        Error::VersionMismatch { received, .. } if received.to_string() == "0.9.0"
    ));
}

#[test]
fn a_file_published_on_another_server_is_not_fetched() {
    let workbench = Workbench::new();
    let other = Workbench::new();
    other.publish_version(NEW_VERSION);
    let files = [MANIFEST_NAME, SIGNATURE_NAME].map(|name| {
        let url = format!("{}/download/v{NEW_VERSION}/{name}", other.server.url());
        json!({ "name": name, "browser_download_url": url })
    });
    let list = json!([{
        "tag_name": format!("v{NEW_VERSION}"),
        "draft": false,
        "prerelease": false,
        "assets": files,
    }]);
    let response = Response::Body(list.to_string().into_bytes());
    workbench.server.set_response("/releases", response);
    let error = check_on_launch(&workbench).unwrap_err();
    assert!(matches!(error, Error::UnreadableManifest(_)));
    assert_eq!(other.server.request_count(), 0);
}

#[test]
fn an_old_version_published_again_is_not_announced() {
    let workbench = Workbench::new();
    workbench.publish_version("0.9.0");
    assert!(matches!(
        check_on_launch(&workbench),
        Ok(UpdateCheck::UpToDate)
    ));
}

#[test]
fn a_signed_version_of_another_app_is_rejected() {
    let workbench = Workbench::new();
    let other = workbench.path().join("other/Other.app");
    create_app(&other, "com.example.other", NEW_VERSION);
    workbench.publish(workbench.upload(&other, NEW_VERSION));
    let error = check_on_launch(&workbench).unwrap_err();
    assert!(matches!(error, Error::DifferentApp { .. }));
}

#[test]
fn an_endless_response_is_cut_off() {
    let workbench = Workbench::new();
    workbench
        .server
        .set_response("/releases", Response::Endless);
    let error = check_on_launch(&workbench).unwrap_err();
    assert!(matches!(error, Error::ResponseTooLarge { .. }));
}

#[test]
fn the_new_version_ends_up_identical_to_the_one_built() {
    let workbench = Workbench::new();
    workbench.publish_version(NEW_VERSION);
    let mut stages = Vec::new();
    let ready = workbench
        .updater()
        .download(&workbench.release(), |stage| {
            if !matches!(stage, UpdateStage::Downloading { received, total } if received != total) {
                stages.push(stage);
            }
            ControlFlow::Continue(())
        })
        .unwrap();
    let total = workbench.release().size();
    assert_eq!(
        stages,
        [
            UpdateStage::Downloading {
                received: total,
                total
            },
            UpdateStage::Extracting,
            UpdateStage::Verifying,
            UpdateStage::Installing
        ]
    );
    assert_ne!(
        snapshot(&workbench.app()),
        snapshot(&workbench.build_reference_app(NEW_VERSION))
    );
    ready.swap().unwrap();
    assert_eq!(
        snapshot(&workbench.app()),
        snapshot(&workbench.build_reference_app(NEW_VERSION))
    );
}

#[test]
fn the_next_launch_deletes_what_was_left_over() {
    let workbench = Workbench::new();
    workbench.publish_version(NEW_VERSION);
    let updater = workbench.updater();
    let ready = updater.download(&workbench.release(), keep_going).unwrap();
    drop(ready.swap().unwrap());
    assert_eq!(names_beside_app(&workbench).len(), 2);
    let newer = workbench.updater_for(&workbench.app(), NEW_VERSION);
    newer.remove_leftovers().unwrap();
    assert_eq!(names_beside_app(&workbench), ["Example.app"]);
    let check = newer.find(Trigger::OnLaunch, SystemTime::now());
    assert!(matches!(check, Ok(UpdateCheck::UpToDate)));
}

#[test]
fn a_tampered_package_of_the_same_size_is_rejected() {
    let workbench = Workbench::new();
    let upload = workbench.upload(&workbench.build_app(NEW_VERSION), NEW_VERSION);
    let mut package = upload.package.clone();
    let middle = package.len() / 2;
    package[middle] ^= 1;
    workbench.publish(ReleaseUpload { package, ..upload });
    let error = download_failure(&workbench);
    assert!(matches!(error, Error::TamperedPackage));
}

#[test]
fn a_cut_short_download_can_be_tried_again() {
    let workbench = Workbench::new();
    let upload = workbench.upload(&workbench.build_app(NEW_VERSION), NEW_VERSION);
    let package = upload.package.clone();
    let path = workbench.publish(upload);
    let cut_short = Response::CutShort {
        full_length: package.len(),
        sent: package[..package.len() / 2].to_vec(),
    };
    workbench.server.set_response(&path, cut_short);
    let error = download_failure(&workbench);
    assert!(matches!(error, Error::DownloadCutShort { .. }));
    let response = Response::Body(package);
    workbench.server.set_response(&path, response);
    let updater = workbench.updater();
    let second = updater.download(&workbench.release(), keep_going);
    assert!(second.unwrap().swap().is_ok());
}

#[test]
fn a_package_smaller_than_the_signed_one_is_rejected() {
    let workbench = Workbench::new();
    let upload = workbench.upload(&workbench.build_app(NEW_VERSION), NEW_VERSION);
    let package = upload.package[..100].to_vec();
    workbench.publish(ReleaseUpload { package, ..upload });
    let error = download_failure(&workbench);
    assert!(matches!(error, Error::DownloadCutShort { .. }));
}

#[test]
fn an_endless_package_stops_at_the_signed_size() {
    let workbench = Workbench::new();
    let path = workbench.publish_version(NEW_VERSION);
    workbench.server.set_response(&path, Response::Endless);
    let error = download_failure(&workbench);
    assert!(matches!(error, Error::ResponseTooLarge { .. }));
}

#[test]
fn canceling_in_the_middle_of_the_download_leaves_no_trace() {
    let workbench = Workbench::new();
    workbench.publish_version(NEW_VERSION);
    let error = workbench
        .updater()
        .download(&workbench.release(), |_| ControlFlow::Break(()))
        .unwrap_err();
    assert!(matches!(error, Error::Canceled));
    assert_eq!(names_beside_app(&workbench), ["Example.app"]);
}

#[test]
fn a_zip_with_a_malicious_path_does_not_write_outside_the_folder() {
    let info = "Example.app/Contents/Info.plist";
    let cases = [
        zip_with(&[ZipEntry::File(info), ZipEntry::File("../escaped")]),
        zip_with(&[
            ZipEntry::File(info),
            ZipEntry::File("Example.app/../../../escaped"),
        ]),
        zip_with(&[
            ZipEntry::File(info),
            ZipEntry::File("Example.app/../escaped"),
        ]),
        zip_with(&[ZipEntry::File(info), ZipEntry::File("/escaped")]),
        zip_with(&[
            ZipEntry::Symlink("Example.app/exit", "../../../.."),
            ZipEntry::File("Example.app/exit/escaped"),
        ]),
        zip_with(&[ZipEntry::File(info), ZipEntry::File("escaped")]),
        zip_with(&[ZipEntry::File("Example/escaped")]),
        zip_with(&[]),
        b"this is not a zip".to_vec(),
    ];
    for (number, package) in cases.into_iter().enumerate() {
        let workbench = Workbench::new();
        workbench.publish(workbench.handmade_upload(IDENTIFIER, NEW_VERSION, package));
        let error = download_failure(&workbench);
        assert!(
            matches!(error, Error::InvalidPackage(_)),
            "case {number}: {error:?}"
        );
        assert!(!workbench.path().join("escaped").exists());
        assert!(!workbench.path().join("Applications/escaped").exists());
    }
}

#[test]
fn a_symlink_out_of_the_app_is_rejected() {
    for target in [
        "/etc/hosts",
        "../../../../etc/hosts",
        "../../neighbor",
        "missing",
    ] {
        let workbench = Workbench::new();
        let package = zip_with(&[
            ZipEntry::File("Example.app/Contents/Info.plist"),
            ZipEntry::Symlink("Example.app/Contents/link", target),
        ]);
        workbench.publish(workbench.handmade_upload(IDENTIFIER, NEW_VERSION, package));
        let error = download_failure(&workbench);
        assert!(
            matches!(error, Error::InvalidPackage(_)),
            "{target}: {error:?}"
        );
    }
}

#[test]
fn a_package_that_grows_too_much_on_extraction_is_rejected() {
    const SIZE: u32 = 123_456;
    const ALMOST_4_GB: u32 = u32::MAX - 1;
    let workbench = Workbench::new();
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for name in ["Example.app/one", "Example.app/two"] {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(&vec![0; SIZE as usize]).unwrap();
    }
    let mut package = zip.finish().unwrap().into_inner();
    let mut replaced = 0;
    for position in 0..package.len() - 4 {
        if package[position..position + 4] == SIZE.to_le_bytes() {
            package[position..position + 4].copy_from_slice(&ALMOST_4_GB.to_le_bytes());
            replaced += 1;
        }
    }
    assert_eq!(replaced, 4);
    workbench.publish(workbench.handmade_upload(IDENTIFIER, NEW_VERSION, package));
    let error = download_failure(&workbench);
    assert!(matches!(error, Error::InvalidPackage(_)), "{error:?}");
}

#[test]
fn a_package_that_claims_one_version_and_brings_another_is_rejected() {
    let workbench = Workbench::new();
    let package = workbench
        .upload(&workbench.build_app("0.9.0"), "0.9.0")
        .package;
    workbench.publish(workbench.handmade_upload(IDENTIFIER, NEW_VERSION, package));
    let error = download_failure(&workbench);
    assert!(matches!(error, Error::VersionMismatch { .. }));
}

#[test]
fn a_package_that_claims_one_app_and_brings_another_is_rejected() {
    let workbench = Workbench::new();
    let other = workbench.path().join("other/Example.app");
    create_app(&other, "com.example.other", NEW_VERSION);
    let package = workbench.upload(&other, NEW_VERSION).package;
    workbench.publish(workbench.handmade_upload(IDENTIFIER, NEW_VERSION, package));
    let error = download_failure(&workbench);
    assert!(matches!(error, Error::DifferentApp { .. }));
}

#[test]
fn a_signed_app_only_accepts_a_version_with_an_unbroken_seal() {
    let workbench = Workbench::new();
    sign_on_this_mac(&workbench.app());
    let new_app = workbench.build_app(NEW_VERSION);
    sign_on_this_mac(&new_app);
    fs::write(new_app.join("Contents/Resources/version"), "tampered").unwrap();
    let zip_path = workbench.path().join("Example.zip");
    package(&new_app, &zip_path).unwrap();
    let rejected = describe(&zip_path, "").unwrap_err();
    assert!(matches!(rejected, Error::BrokenSeal(_)));
    let zip_path = fs::read(zip_path).unwrap();
    workbench.publish(workbench.handmade_upload(IDENTIFIER, NEW_VERSION, zip_path));
    let error = download_failure(&workbench);
    assert!(matches!(error, Error::BrokenSeal(_)), "{error:?}");
}

#[test]
fn the_app_seal_survives_packaging() {
    let workbench = Workbench::new();
    sign_on_this_mac(&workbench.app());
    let new_app = workbench.build_app(NEW_VERSION);
    sign_on_this_mac(&new_app);
    workbench.publish(workbench.upload(&new_app, NEW_VERSION));
    let updater = workbench.updater();
    let ready = updater.download(&workbench.release(), keep_going).unwrap();
    ready.swap().unwrap();
    let verification = Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(workbench.app())
        .status()
        .unwrap();
    assert!(verification.success());
}

#[test]
fn two_updates_at_the_same_time_do_not_collide() {
    let workbench = Workbench::new();
    workbench.publish_version(NEW_VERSION);
    let updater = workbench.updater();
    let release = workbench.release();
    let ready = updater.download(&release, keep_going).unwrap();
    let second = updater.download(&release, keep_going).unwrap_err();
    assert!(matches!(second, Error::AlreadyRunning));
    updater.remove_leftovers().unwrap();
    ready.swap().unwrap();
    assert_eq!(
        snapshot(&workbench.app()),
        snapshot(&workbench.build_reference_app(NEW_VERSION))
    );
}

#[test]
fn a_folder_without_permission_says_what_to_do() {
    let workbench = Workbench::new();
    workbench.publish_version(NEW_VERSION);
    let release = workbench.release();
    let app = workbench.app();
    let folder = app.parent().unwrap();
    fs::set_permissions(folder, fs::Permissions::from_mode(0o555)).unwrap();
    let error = workbench
        .updater()
        .download(&release, keep_going)
        .unwrap_err();
    fs::set_permissions(folder, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(
        &error,
        Error::File { cause, .. } if cause.kind() == ErrorKind::PermissionDenied
    ));
    assert!(error.next_step().starts_with("Move the app"));
}

#[test]
fn an_app_moved_during_the_download_is_not_swapped() {
    let workbench = Workbench::new();
    workbench.publish_version(NEW_VERSION);
    let before = snapshot(&workbench.app());
    let updater = workbench.updater();
    let ready = updater.download(&workbench.release(), keep_going).unwrap();
    let moved_app = workbench.path().join("Moved.app");
    fs::rename(workbench.app(), &moved_app).unwrap();
    let error = ready.swap().unwrap_err();
    assert!(matches!(error, Error::AppMoved));
    assert_eq!(before, snapshot(&moved_app));
}

#[test]
fn an_app_opened_from_a_temporary_folder_asks_to_be_moved() {
    let workbench = Workbench::new();
    workbench.publish_version(NEW_VERSION);
    let temp_path = workbench.path().join("AppTranslocation/d/Example.app");
    create_app(&temp_path, IDENTIFIER, CURRENT_VERSION);
    let error = workbench
        .updater_for(&temp_path, CURRENT_VERSION)
        .download(&workbench.release(), keep_going)
        .unwrap_err();
    assert!(matches!(error, Error::TempFolder));
}

#[test]
fn a_program_outside_an_app_has_nothing_to_update() {
    let workbench = Workbench::new();
    let settings = UpdateSettings {
        url: &workbench.server.url(),
        version: CURRENT_VERSION,
        key: &workbench.public_key(),
    };
    let error = Updater::new(&settings, workbench.state_dir()).unwrap_err();
    assert!(matches!(error, Error::NotInsideApp));
}

#[test]
fn a_package_with_a_malformed_version_is_not_described() {
    let workbench = Workbench::new();
    let app = workbench.path().join("build/Example.app");
    create_app(&app, IDENTIFIER, "1.2");
    let zip_path = workbench.path().join("Example.zip");
    package(&app, &zip_path).unwrap();
    let error = describe(&zip_path, "").unwrap_err();
    assert!(matches!(error, Error::InvalidVersion(version) if version == "1.2"));
}

#[test]
fn a_read_only_folder_in_the_app_does_not_stop_the_cleanup() {
    let workbench = Workbench::new();
    let new_app = workbench.build_app(NEW_VERSION);
    let filler_dir = new_app.join("Contents/Resources/pages");
    fs::set_permissions(&filler_dir, fs::Permissions::from_mode(0o555)).unwrap();
    workbench.publish(workbench.upload(&new_app, NEW_VERSION));
    fs::set_permissions(&filler_dir, fs::Permissions::from_mode(0o755)).unwrap();
    let updater = workbench.updater();
    drop(updater.download(&workbench.release(), keep_going).unwrap());
    updater.remove_leftovers().unwrap();
    assert_eq!(names_beside_app(&workbench), ["Example.app"]);
}

#[test]
fn a_name_github_would_change_is_not_described() {
    let workbench = Workbench::new();
    let zip_path = workbench.path().join("My Example.zip");
    package(&workbench.app(), &zip_path).unwrap();
    let error = describe(&zip_path, "").unwrap_err();
    assert!(matches!(error, Error::InvalidPackage(_)));
}

#[test]
fn the_updater_can_work_off_the_screen_thread() {
    fn moves_to_another_thread<T: Send + Sync + 'static>() {}
    moves_to_another_thread::<Updater>();
    moves_to_another_thread::<rookery_update::Ready>();
    moves_to_another_thread::<rookery_update::Swapped>();
}
