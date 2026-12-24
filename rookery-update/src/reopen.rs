use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::Error;

const WAIT_FOR_STDIN_TO_CLOSE: &str = "read -r _; exec \"$@\"";

pub(crate) fn schedule(app: &Path) -> Result<(), Error> {
    let helper = Command::new("/bin/sh")
        .args(["-c", WAIT_FOR_STDIN_TO_CLOSE, "sh", "/usr/bin/open", "-n"])
        .arg(app)
        .current_dir("/")
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|cause| Error::Program {
            name: "sh",
            cause: cause.to_string(),
        })?;
    keep_stdin_open_until_this_program_exits(helper.stdin);
    Ok(())
}

fn keep_stdin_open_until_this_program_exits<T>(stdin: T) {
    std::mem::forget(stdin);
}
