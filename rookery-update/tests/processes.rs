#[allow(
    dead_code,
    unused_imports,
    reason = "each program uses only part of it"
)]
mod common;

use std::convert::Infallible;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use common::{CURRENT_VERSION, IDENTIFIER, NEW_VERSION, Workbench, create_app, snapshot};
use rookery_update::{Trigger, UpdateCheck, UpdateSettings, UpdateStage, Updater};

const CHILD_ROLE_FLAG: &str = "--child";
const REOPEN_MESSAGE: &str = "page:42?search=\"a b\"; $(echo x)";
const DELAY_BEFORE_SWAP: Duration = Duration::from_millis(2);
const CRASHES_DURING_SWAP: usize = 200;
const CRASHES_ALONG_WHOLE_UPDATE: usize = 100;

fn main() {
    let arguments: Vec<String> = env::args().skip(1).collect();
    if let Some(app) = app_of_this_program() {
        live_as_app(&app);
    } else if arguments
        .first()
        .is_some_and(|role| role == CHILD_ROLE_FLAG)
    {
        update_as_child(&arguments[1..]);
    } else {
        run_test("crash_at_each_stage", crash_at_each_stage);
        run_test("crash_during_the_swap", crash_during_the_swap);
        run_test("crash_at_any_moment", crash_at_any_moment);
        run_test(
            "app_reopens_on_the_new_version",
            app_reopens_on_the_new_version,
        );
    }
}

fn run_test(name: &str, test: fn()) {
    let start = Instant::now();
    test();
    println!("test {name} ... ok ({:.1?})", start.elapsed());
}

fn app_of_this_program() -> Option<PathBuf> {
    let program = env::current_exe().ok()?;
    let app = program.ancestors().nth(3)?;
    app.extension()
        .is_some_and(|extension| extension == "app")
        .then(|| app.to_owned())
}

fn release(updater: &Updater) -> Box<rookery_update::Release> {
    match updater.find(Trigger::OnLaunch, SystemTime::now()) {
        Ok(UpdateCheck::New(release)) => release,
        other => unreachable!("the test published a new version, but got {other:?}"),
    }
}

fn announce(stage: &str) {
    println!("{stage}");
    std::io::stdout()
        .flush()
        .expect("the test reads this output");
}

fn sleep_forever() -> Infallible {
    loop {
        thread::sleep(Duration::from_secs(60));
    }
}

fn update_as_child(arguments: &[String]) {
    let [app, url, key, state, stop_at] = arguments else {
        unreachable!("the test passes five arguments")
    };
    let reach = |stage: &str| {
        if stage == stop_at || stage == "ready" {
            announce(stage);
            spin_wait(DELAY_BEFORE_SWAP);
        }
        if stage == stop_at {
            match sleep_forever() {}
        }
    };
    let settings = UpdateSettings {
        url,
        version: CURRENT_VERSION,
        key,
    };
    let updater =
        Updater::for_app(Path::new(app), &settings, state).expect("the test settings are valid");
    let release = release(&updater);
    let ready = updater
        .download(&release, |update_stage| {
            reach(match update_stage {
                UpdateStage::Downloading { received: 0, .. } => "starting",
                UpdateStage::Downloading { .. } => "downloading",
                UpdateStage::Extracting => "extracting",
                UpdateStage::Verifying => "verifying",
                UpdateStage::Installing => "installing",
            });
            ControlFlow::Continue(())
        })
        .expect("the new version is downloaded");
    reach("ready");
    let swapped = ready.swap().expect("the new version takes its place");
    reach("swapped");
    drop(swapped);
    updater
        .remove_leftovers()
        .expect("the old version is removed");
    reach("cleaned");
}

struct Victim {
    folder: PathBuf,
    app: PathBuf,
    state_dir: PathBuf,
}

impl Victim {
    fn new(workbench: &Workbench, name: &str) -> Self {
        let folder = workbench.path().join("victims").join(name);
        let app = folder.join("Example.app");
        create_app(&app, IDENTIFIER, CURRENT_VERSION);
        let state = folder.join("state");
        Self {
            folder,
            app,
            state_dir: state,
        }
    }

    fn update(&self, workbench: &Workbench, stop_at: &str) -> Child {
        Command::new(env::current_exe().expect("the test knows where it is"))
            .arg(CHILD_ROLE_FLAG)
            .arg(&self.app)
            .args([workbench.server.url(), workbench.public_key()])
            .arg(&self.state_dir)
            .arg(stop_at)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("the child starts")
    }

    fn intact_version(&self, versions: &Versions) -> &'static str {
        let current = snapshot(&self.app);
        if current == versions.old {
            CURRENT_VERSION
        } else {
            assert_eq!(
                current, versions.new,
                "the app is neither the old one nor the new one"
            );
            NEW_VERSION
        }
    }

    fn reopen(&self, workbench: &Workbench, versions: &Versions) -> &'static str {
        let before = self.intact_version(versions);
        let settings = UpdateSettings {
            url: &workbench.server.url(),
            version: before,
            key: &workbench.public_key(),
        };
        Updater::for_app(&self.app, &settings, &self.state_dir)
            .and_then(|updater| updater.remove_leftovers())
            .expect("the next launch tidies the folder");
        assert_eq!(self.intact_version(versions), before);
        let mut names: Vec<_> = fs::read_dir(&self.folder)
            .expect("the folder can be read")
            .map(|entry| entry.expect("the folder can be read").file_name())
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["Example.app", "state"],
            "something was left over from the swap"
        );
        before
    }
}

struct Versions {
    old: common::Snapshot,
    new: common::Snapshot,
}

impl Versions {
    fn of(workbench: &Workbench) -> Self {
        Self {
            old: snapshot(&workbench.app()),
            new: snapshot(&workbench.build_reference_app(NEW_VERSION)),
        }
    }
}

fn kill(mut child: Child) {
    child.kill().expect("the child receives SIGKILL");
    child.wait().expect("the child finishes");
}

fn wait_for_stage(child: &mut Child, stage: &str) {
    let output = child.stdout.take().expect("the child output is read");
    let reached = BufReader::new(output)
        .lines()
        .map_while(Result::ok)
        .any(|line| line == stage);
    assert!(reached, "the child finished before {stage}");
}

fn crash_at_each_stage() {
    let workbench = Workbench::new();
    workbench.publish_version(NEW_VERSION);
    let versions = Versions::of(&workbench);
    for (stage, expected) in [
        ("starting", CURRENT_VERSION),
        ("downloading", CURRENT_VERSION),
        ("extracting", CURRENT_VERSION),
        ("verifying", CURRENT_VERSION),
        ("installing", CURRENT_VERSION),
        ("ready", CURRENT_VERSION),
        ("swapped", NEW_VERSION),
        ("cleaned", NEW_VERSION),
    ] {
        let victim = Victim::new(&workbench, stage);
        let mut child = victim.update(&workbench, stage);
        wait_for_stage(&mut child, stage);
        kill(child);
        assert_eq!(victim.reopen(&workbench, &versions), expected);
    }
}

#[derive(Default)]
struct Scoreboard {
    old_count: AtomicUsize,
    new_count: AtomicUsize,
}

impl Scoreboard {
    fn record(&self, version: &str) {
        let counter = if version == NEW_VERSION {
            &self.new_count
        } else {
            &self.old_count
        };
        counter.fetch_add(1, Ordering::Relaxed);
    }

    fn tally(&self, total: usize) -> (usize, usize) {
        let old_count = self.old_count.load(Ordering::Relaxed);
        let new_count = self.new_count.load(Ordering::Relaxed);
        println!(
            "{total} crashes: {old_count} stayed on the old one, {new_count} on the new one, 0 without an app"
        );
        assert_eq!(old_count + new_count, total);
        (old_count, new_count)
    }
}

fn repeat_in_parallel(total: usize, task: impl Fn(usize) + Sync) {
    let next = AtomicUsize::new(0);
    let cores = thread::available_parallelism().map_or(2, usize::from);
    thread::scope(|scope| {
        for _ in 0..(cores / 2).clamp(1, 8) {
            scope.spawn(|| {
                loop {
                    let number = next.fetch_add(1, Ordering::Relaxed);
                    if number >= total {
                        break;
                    }
                    task(number);
                }
            });
        }
    });
}

fn crash_during_the_swap() {
    const STEP: Duration = Duration::from_micros(20);
    let workbench = Workbench::new();
    workbench.publish_version(NEW_VERSION);
    let versions = Versions::of(&workbench);
    let scoreboard = Scoreboard::default();
    repeat_in_parallel(CRASHES_DURING_SWAP, |number| {
        let victim = Victim::new(&workbench, &format!("swap-{number}"));
        let mut child = victim.update(&workbench, "none");
        wait_for_stage(&mut child, "ready");
        spin_wait(STEP * number as u32);
        kill(child);
        scoreboard.record(victim.reopen(&workbench, &versions));
    });
    let (old_count, new_count) = scoreboard.tally(CRASHES_DURING_SWAP);
    assert!(old_count > 0, "no crash happened before the swap");
    assert!(new_count > 0, "no crash happened after the swap");
}

fn spin_wait(wait: Duration) {
    let start = Instant::now();
    while start.elapsed() < wait {
        std::hint::spin_loop();
    }
}

fn crash_at_any_moment() {
    let workbench = Workbench::new();
    workbench.publish_version(NEW_VERSION);
    let versions = Versions::of(&workbench);
    let full_run = Victim::new(&workbench, "full");
    let start = Instant::now();
    let mut child = full_run.update(&workbench, "none");
    assert!(child.wait().expect("the child finishes").success());
    let duration = start.elapsed();
    let scoreboard = Scoreboard::default();
    repeat_in_parallel(CRASHES_ALONG_WHOLE_UPDATE, |number| {
        let victim = Victim::new(&workbench, &format!("path-{number}"));
        let child = victim.update(&workbench, "none");
        thread::sleep(duration * 3 * number as u32 / CRASHES_ALONG_WHOLE_UPDATE as u32);
        kill(child);
        scoreboard.record(victim.reopen(&workbench, &versions));
    });
    scoreboard.tally(CRASHES_ALONG_WHOLE_UPDATE);
}

fn put_this_program_in_app(app: &Path) {
    let program = env::current_exe().expect("the test knows where it is");
    fs::copy(program, app.join("Contents/MacOS/example")).expect("the program goes into the app");
}

fn app_reopens_on_the_new_version() {
    let workbench = Workbench::new();
    put_this_program_in_app(&workbench.app());
    let new_app = workbench.build_app(NEW_VERSION);
    put_this_program_in_app(&new_app);
    workbench.publish(workbench.upload(&new_app, NEW_VERSION));
    let folder = workbench.app().with_file_name("");
    let settings = [
        workbench.server.url(),
        workbench.public_key(),
        workbench.state_dir().display().to_string(),
    ];
    fs::write(folder.join("settings"), settings.join("\n")).expect("the settings are written");
    let old_run = Command::new(workbench.app().join("Contents/MacOS/example"))
        .status()
        .expect("the old app opens");
    assert!(old_run.success());
    let log = folder.join("log");
    let limit = Instant::now() + Duration::from_secs(60);
    let log_text = loop {
        let text = fs::read_to_string(&log).unwrap_or_default();
        if text.lines().count() >= 2 {
            break text;
        }
        assert!(Instant::now() < limit, "the new app did not open: {text}");
        thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(
        log_text,
        format!("{CURRENT_VERSION} closed\n{NEW_VERSION} opened with {REOPEN_MESSAGE}\n")
    );
    let leftover_count = fs::read_dir(&folder).map_or(0, Iterator::count);
    assert_eq!(
        leftover_count, 3,
        "only the app, the settings, and the log remain"
    );
}

fn live_as_app(app: &Path) {
    let folder = app.with_file_name("");
    let settings = fs::read_to_string(folder.join("settings")).expect("the test left the settings");
    let version = fs::read_to_string(app.join("Contents/Resources/version"))
        .expect("the app knows its own version");
    let mut lines = settings.lines();
    let mut next_line = || lines.next().expect("the test wrote three lines");
    let (url, key, state) = (next_line(), next_line(), next_line());
    let settings = UpdateSettings {
        url,
        version: &version,
        key,
    };
    let updater = Updater::new(&settings, state).expect("the program is in an .app");
    let event = if version == CURRENT_VERSION {
        updater
            .download(&release(&updater), |_| ControlFlow::Continue(()))
            .and_then(rookery_update::Ready::swap)
            .and_then(|swapped| swapped.reopen(REOPEN_MESSAGE))
            .expect("the app updates itself");
        thread::sleep(Duration::from_millis(500));
        "closed".to_owned()
    } else {
        let text = updater
            .take_message()
            .expect("the text can be read")
            .unwrap_or_default();
        updater
            .remove_leftovers()
            .expect("the old version can be deleted");
        format!("opened with {text}")
    };
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join("log"))
        .and_then(|mut log| writeln!(log, "{version} {event}"))
        .expect("the log is written");
}
