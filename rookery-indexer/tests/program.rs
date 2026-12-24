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
        Self::at("biblioteca")
    }

    fn at(name: &str) -> Self {
        let folder = tempfile::tempdir().expect("a pasta temporária pode ser criada");
        let library = folder.path().join(name);
        fs::create_dir(&library).expect("a biblioteca de teste pode ser criada");
        let workshop = Self { folder, library };
        fs::create_dir(workshop.model()).expect("o modelo de teste pode ser criado");
        workshop
    }

    fn model(&self) -> PathBuf {
        self.folder.path().join("modelo")
    }

    fn client(&self) -> Client {
        Client::new(&self.library, self.model())
            .with_program(PROGRAM)
            .with_idle_timeout(IDLE_TIMEOUT)
    }

    fn steps_per_item(&self, steps: usize) {
        fs::write(self.model().join("passos"), steps.to_string())
            .expect("o modelo de teste pode ser mudado");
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
        let openings = self.recorded("aberturas");
        let process = openings.last().expect("o programa abriu o modelo");
        let output = Command::new("kill")
            .args(["-9", process])
            .status()
            .expect("o kill existe");
        assert!(output.success());
        wait("o programa cair", || !self.is_open());
    }

    fn image(&self, name: &str, color: [u8; 3]) -> Content {
        let path = self.folder.path().join(name);
        RgbImage::from_pixel(64, 48, Rgb(color))
            .save_with_format(&path, ImageFormat::Png)
            .expect("a imagem de teste pode ser gravada");
        Content::Image(path)
    }
}

impl Drop for Workshop {
    fn drop(&mut self) {
        if self.is_open()
            && let Some(process) = self.recorded("aberturas").last()
        {
            let _already_gone = Command::new("kill").args(["-9", process]).status();
        }
    }
}

fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !done() {
        assert!(Instant::now() < deadline, "demorou demais: {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn wait_for_queue(client: &Client) -> IndexStatus {
    let mut last = None;
    wait("a fila acabar", || {
        let status = client.status().expect("o programa responde");
        let finished = status.queued == 0;
        last = Some(status);
        finished
    });
    last.expect("a situação foi lida")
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
    let size = u32::try_from(message.len()).expect("a mensagem de teste é pequena");
    stream
        .write_all(&size.to_le_bytes())
        .and_then(|()| stream.write_all(message.as_bytes()))
        .expect("o programa recebe a mensagem");
    let mut size = [0; 4];
    stream.read_exact(&mut size).expect("o programa responde");
    let mut reply = vec![0; u32::from_le_bytes(size) as usize];
    stream
        .read_exact(&mut reply)
        .expect("a resposta vem inteira");
    serde_json::from_slice(&reply).expect("a resposta é um json")
}

#[test]
fn finds_texts_and_images_by_meaning() {
    let workshop = Workshop::new();
    let client = workshop.client();
    client
        .index(&[
            text(1, "gato"),
            text(2, "carro"),
            NewItem {
                item: item(3),
                content: workshop.image("verde.png", [10, 200, 10]),
            },
            NewItem {
                item: item(4),
                content: workshop.image("azul.png", [10, 10, 200]),
            },
        ])
        .unwrap();
    let status = wait_for_queue(&client);
    assert_eq!((status.ready, status.damaged.len()), (4, 0));

    let matches = client.search("felino", 2, Candidates::All).unwrap();
    let mut cats = items(&matches);
    cats.sort_unstable();
    assert_eq!(cats, [item(1), item(3)]);
    assert!(matches[0].similarity > 0.9);

    let only_two = Candidates::Only(vec![item(2), item(4)]);
    let matches = client.search("areia", 10, only_two).unwrap();
    assert_eq!(items(&matches), [item(4), item(2)]);

    let vector: Vector = client.phrase_vector("automóvel").unwrap();
    let matches = client.nearest(vector, 1, Candidates::All).unwrap();
    assert_eq!(items(&matches), [item(2)]);

    let stored = client.stored_vector(item(4)).unwrap().unwrap();
    let matches = client.nearest(stored, 1, Candidates::All).unwrap();
    assert_eq!(items(&matches), [item(4)]);
    assert_eq!(client.stored_vector(item(9)).unwrap(), None);

    client.forget(&[item(2)]).unwrap();
    let matches = client.search("carro", 10, Candidates::All).unwrap();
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
                    client.phrase_vector("gato").unwrap();
                }
            });
        }
    });
    assert_eq!(workshop.recorded("aberturas").len(), 1);
}

#[test]
fn the_next_request_restarts_a_crashed_program() {
    let workshop = Workshop::new();
    let client = workshop.client();
    client.phrase_vector("gato").unwrap();
    workshop.crash();
    client.phrase_vector("gato").unwrap();
    assert_eq!(workshop.recorded("aberturas").len(), 2);
}

#[test]
fn the_queue_resumes_after_a_crash() {
    let workshop = Workshop::new();
    workshop.steps_per_item(5);
    let client = workshop.client();
    let new_items: Vec<_> = (0..30).map(|n| text(n, "gato")).collect();
    client.index(&new_items).unwrap();
    wait("alguns itens prontos", || {
        client.status().unwrap().ready >= 3
    });
    workshop.crash();
    let status = wait_for_queue(&client);
    assert_eq!((status.ready, status.damaged.len()), (30, 0));
    assert!(workshop.recorded("leituras").len() < 35);
}

#[test]
fn a_damaged_file_is_marked_and_the_others_go_on() {
    let workshop = Workshop::new();
    let broken = workshop.folder.path().join("quebrada.png");
    fs::write(&broken, b"\x89PNG\r\n\x1a\n quebrada").unwrap();
    let client = workshop.client();
    client
        .index(&[
            text(1, "gato"),
            NewItem {
                item: item(2),
                content: Content::Image(broken),
            },
            text(3, "carro"),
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
        .index(&[text(1, "gato"), text(2, "carro"), text(3, "derrubar")])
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
    let error = client.phrase_vector("derrubar").unwrap_err();
    assert!(matches!(error, Error::Stopped(_)), "{error}");
    client.phrase_vector("gato").unwrap();
}

#[test]
fn search_does_not_wait_for_the_item_being_indexed() {
    let workshop = Workshop::new();
    workshop.steps_per_item(150);
    let client = workshop.client();
    client
        .index(&[text(1, "gato"), text(2, "gato"), text(3, "gato")])
        .unwrap();
    wait("a leitura começar", || {
        !workshop.recorded("leituras").is_empty()
    });
    let start = Instant::now();
    client.search("gato", 5, Candidates::All).unwrap();
    assert!(start.elapsed() < Duration::from_millis(700));
    assert_eq!(client.status().unwrap().ready, 0);
}

#[test]
fn closes_by_itself_after_being_idle_and_comes_back_when_called() {
    let workshop = Workshop::new();
    let client = workshop.client().with_idle_timeout(Duration::from_secs(1));
    client.index(&[text(1, "gato")]).unwrap();
    wait_for_queue(&client);
    let address = workshop.library.join("indexador.sock");
    assert!(workshop.is_open() && address.exists());
    wait("o programa fechar", || !workshop.is_open());
    assert!(!address.exists());
    let matches = client.search("gato", 1, Candidates::All).unwrap();
    assert_eq!(items(&matches), [item(1)]);
}

#[test]
fn a_library_at_a_long_path_works() {
    let workshop = Workshop::at(&"comprida".repeat(20));
    let client = workshop.client().with_idle_timeout(Duration::from_secs(1));
    client.phrase_vector("gato").unwrap();
    assert!(workshop.is_open());
    assert!(!workshop.library.join("indexador.sock").exists());
    wait("o programa fechar", || !workshop.is_open());
}

#[test]
fn a_copy_of_the_library_has_its_own_program() {
    let workshop = Workshop::new();
    let client = workshop.client();
    client.index(&[text(1, "gato")]).unwrap();
    wait_for_queue(&client);
    let copy = workshop.folder.path().join("cópia");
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
    let error = client.phrase_vector("travar").unwrap_err();
    assert!(matches!(error, Error::Timeout), "{error}");
    assert!(start.elapsed() < Duration::from_secs(3));
}

#[test]
fn without_a_model_the_reply_is_clear_and_the_queue_waits_for_it() {
    let workshop = Workshop::new();
    fs::remove_dir(workshop.model()).unwrap();
    let client = workshop.client();
    client.index(&[text(1, "gato")]).unwrap();
    for _ in 0..5 {
        let error = client.search("gato", 1, Candidates::All).unwrap_err();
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
        .with_program(workshop.folder.path().join("nenhum"));
    let error = client.warm_up().unwrap_err();
    assert!(matches!(error, Error::File { .. }), "{error}");
}

#[test]
fn a_program_that_does_not_open_tells_why() {
    let workshop = Workshop::new();
    fs::write(workshop.library.join("vetores.db"), "x".repeat(8192)).unwrap();
    let error = workshop.client().warm_up().unwrap_err();
    assert!(
        matches!(&error, Error::Stopped(reason) if reason.contains("banco")),
        "{error}"
    );
}

#[test]
fn an_old_program_gives_way_to_a_newer_one() {
    let workshop = Workshop::new();
    let client = workshop.client();
    client.warm_up().unwrap();
    let mut stream = UnixStream::connect(workshop.library.join("indexador.sock")).unwrap();
    let reply = ask(&mut stream, &json!({ "versao": 99, "corpo": "Novidade" }));
    assert_eq!(reply["versao"], 1);
    assert_eq!(
        reply["corpo"],
        json!({ "Falha": { "Versao": { "programa": 1 } } })
    );
    wait("o programa antigo fechar", || !workshop.is_open());
    client.warm_up().unwrap();
}

#[test]
fn deleted_vectors_can_be_rebuilt() {
    let workshop = Workshop::new();
    let client = workshop.client();
    let all = [item(1), item(2)];
    client.index(&[text(1, "gato"), text(2, "carro")]).unwrap();
    wait_for_queue(&client);
    assert!(client.missing(&all).unwrap().is_empty());
    workshop.crash();
    for file_name in ["vetores.db", "vetores.db-wal", "vetores.db-shm"] {
        fs::remove_file(workshop.library.join(file_name)).unwrap();
    }
    assert_eq!(client.missing(&all).unwrap(), all);
    client.index(&[text(1, "gato"), text(2, "carro")]).unwrap();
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
                content: workshop.image("azul.png", [10, 10, 200]),
            },
            text(1, "carro"),
            text(2, "gato"),
        ])
        .unwrap();
    assert_eq!(wait_for_queue(&client).ready, 2);
    let best = |phrase| {
        let matches = client.search(phrase, 10, Candidates::All).unwrap();
        assert_eq!(matches.len(), 2);
        matches[0]
    };
    assert_eq!(best("automóvel").item, item(1));
    assert_eq!(best("areia").item, item(1));
    client.forget_description(&[item(1)]).unwrap();
    assert!(best("automóvel").similarity < 0.5);
    assert_eq!(best("areia").item, item(1));
}

#[test]
fn the_text_inside_the_file_counts() {
    let workshop = Workshop::new();
    let client = workshop.client();
    let file = workshop.folder.path().join("notas.txt");
    fs::write(&file, "gato").unwrap();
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
            text(2, "carro"),
        ])
        .unwrap();
    wait_for_queue(&client);
    let matches = client.search("felino", 1, Candidates::All).unwrap();
    assert_eq!(items(&matches), [item(1)]);
}
