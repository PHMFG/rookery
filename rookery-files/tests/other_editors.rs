use std::fs;
use std::path::Path;
use std::sync::Barrier;
use std::thread::{scope, sleep};
use std::time::Duration;

use rookery_files::{Error, Expected, read, write};

const ROUNDS: u64 = 600;

fn save_like_an_editor(path: &Path, text: &str) {
    let aside = path.with_extension("editor");
    fs::write(&aside, text).expect("the test folder answers");
    fs::rename(aside, path).expect("the test folder answers");
}

#[test]
fn what_another_editor_saves_during_a_write_is_never_lost() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("page.md");
    for round in 0..ROUNDS {
        fs::write(&path, "start").unwrap();
        let start = Barrier::new(2);
        scope(|scope| {
            scope.spawn(|| {
                start.wait();
                let contents = read(&path).unwrap();
                let text = [&contents.bytes[..], b" and ours"].concat();
                match write(&path, &text, Expected::Revision(contents.revision)) {
                    Ok(_) | Err(Error::Changed { .. }) => {}
                    Err(cause) => panic!("{cause}"),
                }
            });
            start.wait();
            sleep(Duration::from_micros(round * 7 % 900));
            save_like_an_editor(&path, "the editor");
        });
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("the editor"), "round {round}: {text}");
    }
}
