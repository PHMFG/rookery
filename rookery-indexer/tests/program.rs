use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use image::{ImageFormat, Rgb, RgbImage};
use rookery_indexer::{
    Candidates, Client, Content, Error, Failure, IndexStatus, ItemKey, Match, NewItem, Vector,
};
use serde_json::{Value, json};
use tempfile::TempDir;

const PROGRAM: &str = env!("CARGO_BIN_EXE_rookery-indexer-falso");
const IDLE_TIMEOUT: Duration = Duration::from_secs(20);
const PATIENCE: Duration = Duration::from_secs(30);

struct Workshop {
    folder: TempDir,
    library: PathBuf,
}

impl Workshop {
    fn new() -> Self {
        Self::at("library")
    }

    fn at(name: &str) -> Self {
        let folder = tempfile::tempdir().expect("the temporary folder can be created");
        let library = folder.path().join(name);
        fs::create_dir(&library).expect("the test library can be created");
        let workshop = Self { folder, library };
        fs::create_dir(workshop.model()).expect("the test model can be created");
        workshop
    }

    fn model(&self) -> PathBuf {
        self.folder.path().join("model")
    }

    fn client(&self) -> Client {
        Client::new(&self.library, self.model())
            .with_program(PROGRAM)
            .with_idle_timeout(IDLE_TIMEOUT)
    }

    fn steps_per_item(&self, steps: usize) {
        fs::write(self.model().join("steps"), steps.to_string())
            .expect("the test model can be changed");
    }

    fn recorded(&self, name: &str) -> Vec<String> {
        fs::read_to_string(self.model().join(name))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn is_open(&self) -> bool {
        File::open(self.library.join("indexador.trava")).is_ok_and(|lock| lock.try_lock().is_err())
    }

    fn crash(&self) {
        let openings = self.recorded("openings");
        let process = openings.last().expect("the program opened the model");
        let output = Command::new("kill")
            .args(["-9", process])
            .status()
            .expect("kill exists");
        assert!(output.success());
        wait("the program to crash", || !self.is_open());
    }

    fn image(&self, name: &str, color: [u8; 3]) -> Content {
        let path = self.folder.path().join(name);
        RgbImage::from_pixel(64, 48, Rgb(color))
            .save_with_format(&path, ImageFormat::Png)
            .expect("the test image can be written");
        Content::Image(path)
    }
}

impl Drop for Workshop {
    fn drop(&mut self) {
        if self.is_open()
            && let Some(process) = self.recorded("openings").last()
        {
            let _already_gone = Command::new("kill").args(["-9", process]).status();
        }
    }
}

fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !done() {
        assert!(Instant::now() < deadline, "took too long: {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn wait_for_queue(client: &Client) -> IndexStatus {
    let mut last = None;
    wait("the queue to finish", || {
        let status = client.status().expect("the program responds");
        let finished = status.queued == 0;
        last = Some(status);
        finished
    });
    last.expect("the status was read")
}

fn item(number: u32) -> ItemKey {
    ItemKey::from(u128::from(number).to_be_bytes())
}

fn text(number: u32, text: &str) -> NewItem {
    NewItem {
        item: item(number),
        content: Content::Text {
            title: None,
            text: text.into(),
        },
    }
}

fn items(matches: &[Match]) -> Vec<ItemKey> {
    matches.iter().map(|hit| hit.item).collect()
}

fn ask(stream: &mut UnixStream, message: &Value) -> Value {
    let message = message.to_string();
    let size = u32::try_from(message.len()).expect("the test message is small");
    stream
        .write_all(&size.to_le_bytes())
        .and_then(|()| stream.write_all(message.as_bytes()))
        .expect("the program receives the message");
    let mut size = [0; 4];
    stream.read_exact(&mut size).expect("the program responds");
    let mut reply = vec![0; u32::from_le_bytes(size) as usize];
    stream
        .read_exact(&mut reply)
        .expect("the reply arrives whole");
    serde_json::from_slice(&reply).expect("the reply is JSON")
}

#[test]
fn finds_texts_and_images_by_meaning() {
    let workshop = Workshop::new();
    let client = workshop.client();
    client
        .index(&[
            text(1, "cat"),
            text(2, "car"),
            NewItem {
                item: item(3),
                content: workshop.image("green.png", [10, 200, 10]),
            },
            NewItem {
                item: item(4),
                content: workshop.image("blue.png", [10, 10, 200]),
            },
        ])
        .unwrap();
    let status = wait_for_queue(&client);
    assert_eq!((status.ready, status.damaged.len()), (4, 0));

    let matches = client.search("feline", 2, Candidates::All).unwrap();
    let mut cats = items(&matches);
    cats.sort_unstable();
    assert_eq!(cats, [item(1), item(3)]);
    assert!(matches[0].similarity > 0.9);

    let only_two = Candidates::Only(vec![item(2), item(4)]);
    let matches = client.search("sand", 10, only_two).unwrap();
    assert_eq!(items(&matches), [item(4), item(2)]);

    let vector: Vector = client.phrase_vector("automobile").unwrap();
    let matches = client.nearest(vector, 1, Candidates::All).unwrap();
    assert_eq!(items(&matches), [item(2)]);

    let stored = client.stored_vector(item(4)).unwrap().unwrap();
    let matches = client.nearest(stored, 1, Candidates::All).unwrap();
    assert_eq!(items(&matches), [item(4)]);
    assert_eq!(client.stored_vector(item(9)).unwrap(), None);

    client.forget(&[item(2)]).unwrap();
    let matches = client.search("car", 10, Candidates::All).unwrap();
    assert!(!items(&matches).contains(&item(2)));
}

#[test]
fn three_programs_at_once_open_the_model_only_once() {
    let workshop = Workshop::new();
    thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| {
                let client = workshop.client();
                for _ in 0..20 {
                    client.phrase_vector("cat").unwrap();
                }
            });
        }
    });
    assert_eq!(workshop.recorded("openings").len(), 1);
}

#[test]
fn the_next_request_restarts_a_crashed_program() {
    let workshop = Workshop::new();
    let client = workshop.client();
    client.phrase_vector("cat").unwrap();
    workshop.crash();
    client.phrase_vector("cat").unwrap();
    assert_eq!(workshop.recorded("openings").len(), 2);
}

#[test]
fn the_queue_resumes_after_a_crash() {
    let workshop = Workshop::new();
    workshop.steps_per_item(5);
    let client = workshop.client();
    let new_items: Vec<_> = (0..30).map(|n| text(n, "cat")).collect();
    client.index(&new_items).unwrap();
    wait("a few items to be ready", || {
        client.status().unwrap().ready >= 3
    });
    workshop.crash();
    let status = wait_for_queue(&client);
    assert_eq!((status.ready, status.damaged.len()), (30, 0));
    assert!(workshop.recorded("reads").len() < 35);
}

#[test]
fn a_damaged_file_is_marked_and_the_others_go_on() {
    let workshop = Workshop::new();
    let broken = workshop.folder.path().join("broken.png");
    fs::write(&broken, b"\x89PNG\r\n\x1a\n broken").unwrap();
    let client = workshop.client();
    client
        .index(&[
            text(1, "cat"),
            NewItem {
                item: item(2),
                content: Content::Image(broken),
            },
            text(3, "car"),
        ])
        .unwrap();
    let status = wait_for_queue(&client);
    assert_eq!(status.ready, 2);
    assert_eq!(status.damaged.len(), 1);
    assert_eq!(status.damaged[0].item, item(2));
    assert!(!status.damaged[0].reason.is_empty());
}

#[test]
fn an_item_that_crashes_the_program_does_not_block_the_queue() {
    let workshop = Workshop::new();
    let client = workshop.client();
    client
        .index(&[text(1, "cat"), text(2, "car"), text(3, "crash")])
        .unwrap();
    let status = wait_for_queue(&client);
    assert_eq!(status.ready, 2);
    assert_eq!(status.damaged.len(), 1);
    assert_eq!(status.damaged[0].item, item(3));
}

#[test]
fn a_phrase_that_crashes_the_program_becomes_an_error_not_an_endless_retry() {
    let workshop = Workshop::new();
    let client = workshop.client();
    let error = client.phrase_vector("crash").unwrap_err();
    assert!(matches!(error, Error::Stopped(_)), "{error}");
    client.phrase_vector("cat").unwrap();
}

#[test]
fn search_does_not_wait_for_the_item_being_indexed() {
    let workshop = Workshop::new();
    workshop.steps_per_item(150);
    let client = workshop.client();
    client
        .index(&[text(1, "cat"), text(2, "cat"), text(3, "cat")])
        .unwrap();
    wait("reading to start", || {
        !workshop.recorded("reads").is_empty()
    });
    let start = Instant::now();
    client.search("cat", 5, Candidates::All).unwrap();
    assert!(start.elapsed() < Duration::from_millis(700));
    assert_eq!(client.status().unwrap().ready, 0);
}

#[test]
fn closes_by_itself_after_being_idle_and_comes_back_when_called() {
    let workshop = Workshop::new();
    let client = workshop.client().with_idle_timeout(Duration::from_secs(1));
    client.index(&[text(1, "cat")]).unwrap();
    wait_for_queue(&client);
    let address = workshop.library.join("indexador.sock");
    assert!(workshop.is_open() && address.exists());
    wait("the program to close", || !workshop.is_open());
    assert!(!address.exists());
    let matches = client.search("cat", 1, Candidates::All).unwrap();
    assert_eq!(items(&matches), [item(1)]);
}

#[test]
fn a_library_at_a_long_path_works() {
    let workshop = Workshop::at(&"longname".repeat(20));
    let client = workshop.client().with_idle_timeout(Duration::from_secs(1));
    client.phrase_vector("cat").unwrap();
    assert!(workshop.is_open());
    assert!(!workshop.library.join("indexador.sock").exists());
    wait("the program to close", || !workshop.is_open());
}

#[test]
fn a_copy_of_the_library_has_its_own_program() {
    let workshop = Workshop::new();
    let client = workshop.client();
    client.index(&[text(1, "cat")]).unwrap();
    wait_for_queue(&client);
    let copy = workshop.folder.path().join("copy of café");
    fs::create_dir(&copy).unwrap();
    fs::copy(
        workshop.library.join("indexador.trava"),
        copy.join("indexador.trava"),
    )
    .unwrap();
    let from_copy = Client::new(&copy, workshop.model())
        .with_program(PROGRAM)
        .with_idle_timeout(Duration::from_secs(1));
    assert_eq!(from_copy.status().unwrap().ready, 0);
}

#[test]
fn every_request_has_a_deadline() {
    let workshop = Workshop::new();
    let client = workshop.client().with_timeout(Duration::from_millis(500));
    let start = Instant::now();
    let error = client.phrase_vector("hang").unwrap_err();
    assert!(matches!(error, Error::Timeout), "{error}");
    assert!(start.elapsed() < Duration::from_secs(3));
}

#[test]
fn without_a_model_the_reply_is_clear_and_the_queue_waits_for_it() {
    let workshop = Workshop::new();
    fs::remove_dir(workshop.model()).unwrap();
    let client = workshop.client();
    client.index(&[text(1, "cat")]).unwrap();
    for _ in 0..5 {
        let error = client.search("cat", 1, Candidates::All).unwrap_err();
        assert!(
            matches!(error, Error::Program(Failure::ModelMissing)),
            "{error}"
        );
    }
    let status = client.status().unwrap();
    assert_eq!((status.queued, status.damaged.len()), (1, 0));
    fs::create_dir(workshop.model()).unwrap();
    assert_eq!(wait_for_queue(&client).ready, 1);
}

#[test]
fn without_the_program_the_error_names_the_path() {
    let workshop = Workshop::new();
    let client = workshop
        .client()
        .with_program(workshop.folder.path().join("none"));
    let error = client.warm_up().unwrap_err();
    assert!(matches!(error, Error::File { .. }), "{error}");
}

#[test]
fn a_program_that_does_not_open_tells_why() {
    let workshop = Workshop::new();
    fs::write(workshop.library.join("vetores.db"), "x".repeat(8192)).unwrap();
    let error = workshop.client().warm_up().unwrap_err();
    assert!(
        matches!(&error, Error::Stopped(reason) if reason.contains("database")),
        "{error}"
    );
}

#[test]
fn an_old_program_gives_way_to_a_newer_one() {
    let workshop = Workshop::new();
    let client = workshop.client();
    client.warm_up().unwrap();
    let mut stream = UnixStream::connect(workshop.library.join("indexador.sock")).unwrap();
    let reply = ask(
        &mut stream,
        &json!({ "versao": 99, "corpo": "SomethingNew" }),
    );
    assert_eq!(reply["versao"], 1);
    assert_eq!(
        reply["corpo"],
        json!({ "Falha": { "Versao": { "programa": 1 } } })
    );
    wait("the old program to close", || !workshop.is_open());
    client.warm_up().unwrap();
}

#[test]
fn deleted_vectors_can_be_rebuilt() {
    let workshop = Workshop::new();
    let client = workshop.client();
    let all = [item(1), item(2)];
    client.index(&[text(1, "cat"), text(2, "car")]).unwrap();
    wait_for_queue(&client);
    assert!(client.missing(&all).unwrap().is_empty());
    workshop.crash();
    for file_name in ["vetores.db", "vetores.db-wal", "vetores.db-shm"] {
        fs::remove_file(workshop.library.join(file_name)).unwrap();
    }
    assert_eq!(client.missing(&all).unwrap(), all);
    client.index(&[text(1, "cat"), text(2, "car")]).unwrap();
    assert_eq!(wait_for_queue(&client).ready, 2);
}

#[test]
fn the_description_helps_find_it_and_is_removed_without_taking_the_image() {
    let workshop = Workshop::new();
    let client = workshop.client();
    client
        .index(&[
            NewItem {
                item: item(1),
                content: workshop.image("blue.png", [10, 10, 200]),
            },
            text(1, "car"),
            text(2, "cat"),
        ])
        .unwrap();
    assert_eq!(wait_for_queue(&client).ready, 2);
    let best = |phrase| {
        let matches = client.search(phrase, 10, Candidates::All).unwrap();
        assert_eq!(matches.len(), 2);
        matches[0]
    };
    assert_eq!(best("automobile").item, item(1));
    assert_eq!(best("sand").item, item(1));
    client.forget_description(&[item(1)]).unwrap();
    assert!(best("automobile").similarity < 0.5);
    assert_eq!(best("sand").item, item(1));
}

#[test]
fn the_text_inside_the_file_counts() {
    let workshop = Workshop::new();
    let client = workshop.client();
    let file = workshop.folder.path().join("notes.txt");
    fs::write(&file, "cat").unwrap();
    client
        .index(&[
            NewItem {
                item: item(1),
                content: Content::Document {
                    title: None,
                    text: String::new(),
                    file,
                },
            },
            text(2, "car"),
        ])
        .unwrap();
    wait_for_queue(&client);
    let matches = client.search("feline", 1, Candidates::All).unwrap();
    assert_eq!(items(&matches), [item(1)]);
}
