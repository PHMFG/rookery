use std::env;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::{TaskResult, root, run};

const SIZE_IN_SECTORS: u32 = 1_048_576;
const TESTS: [&str; 3] = [
    "journal_rewritten",
    "journal_of_another_database",
    "lost_while_open",
];
const FORMATS: [Format; 2] = [Format::ExFat, Format::Fat32];

#[derive(Clone, Copy)]
enum Format {
    ExFat,
    Fat32,
}

struct MemoryDisk {
    device: String,
    folder: PathBuf,
}

impl Format {
    fn name(self) -> &'static str {
        match self {
            Self::ExFat => "exFAT",
            Self::Fat32 => "FAT32",
        }
    }

    fn command(self) -> Command {
        match self {
            Self::ExFat => Command::new("newfs_exfat"),
            Self::Fat32 => {
                let mut format = Command::new("newfs_msdos");
                format.args(["-F", "32"]);
                format
            }
        }
    }
}

impl MemoryDisk {
    fn with(format: Format) -> TaskResult<Self> {
        let this_checkout = fs::metadata(root())?.ino().to_string();
        let folder = env::temp_dir()
            .join("rookery-disks")
            .join(this_checkout)
            .join(format.name());
        detach(&folder);
        fs::create_dir_all(&folder)?;
        let disk = Self {
            device: attach()?,
            folder,
        };
        run(format.command().args(["-v", "ROOKERY", &disk.device]))?;
        run(Command::new("diskutil")
            .args(["mount", "nobrowse", "-mountPoint"])
            .arg(&disk.folder)
            .arg(&disk.device))?;
        disk.require_mounted()?;
        Ok(disk)
    }

    fn require_mounted(&self) -> TaskResult<()> {
        let outside = fs::metadata(env::temp_dir())?.dev();
        if fs::metadata(&self.folder)?.dev() == outside {
            return Err(format!("{} is not another disk", self.folder.display()).into());
        }
        Ok(())
    }
}

impl Drop for MemoryDisk {
    fn drop(&mut self) {
        detach(Path::new(&self.device));
    }
}

pub fn test_all() -> TaskResult<()> {
    if env::var_os("GITHUB_ACTIONS").is_none() {
        return Err(
            "a disk in memory can stop macOS from mounting others: this runs on GitHub".into(),
        );
    }
    let mut broken = Vec::new();
    for format in FORMATS {
        println!("testing the library on {}", format.name());
        let disk = MemoryDisk::with(format)?;
        if test_on(&disk.folder).is_err() {
            broken.push(format.name());
        }
    }
    if broken.is_empty() {
        Ok(())
    } else {
        Err(format!("the library fails on: {}", broken.join(", ")).into())
    }
}

fn test_on(folder: &Path) -> TaskResult<()> {
    run(Command::new(env!("CARGO"))
        .current_dir(root())
        .env("TMPDIR", folder)
        .args(["test", "--package", "rookery-store"])
        .args(TESTS.iter().flat_map(|test| ["--test", test]))
        .args(["--no-fail-fast", "--", "--show-output"]))
}

fn attach() -> TaskResult<String> {
    let reply = Command::new("hdiutil")
        .args(["attach", "-nomount"])
        .arg(format!("ram://{SIZE_IN_SECTORS}"))
        .output()?;
    let device = String::from_utf8(reply.stdout)?.trim().to_owned();
    if reply.status.success() && device.starts_with("/dev/disk") {
        Ok(device)
    } else {
        Err("macOS did not create a disk in memory".into())
    }
}

fn detach(disk: &Path) {
    let _nothing_was_attached = Command::new("hdiutil")
        .args(["detach", "-force"])
        .arg(disk)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}
