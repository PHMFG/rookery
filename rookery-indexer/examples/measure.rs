use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use rookery_indexer::{Candidates, Client, Content, DIMENSIONS, ItemKey, NewItem};
use rusqlite::{Connection, params};

const VECTORS: u32 = 100_000;
const CLIENTS: usize = 3;
const IDLE_TIMEOUT: Duration = Duration::from_secs(3);
const BETWEEN_REQUESTS: Duration = Duration::from_millis(37);
const PHRASES: [&str; 8] = [
    "cats",
    "a car on the street",
    "chocolate cake recipe",
    "beach with palm trees in the late afternoon",
    "programming in rust",
    "dog running on the grass",
    "book fair poster",
    "ideas for the living room",
];
const TEXT: &str = "The cat sleeps on the sofa while the rain falls outside. ";

type MeasureResult<T> = Result<T, Box<dyn Error>>;

fn main() -> MeasureResult<()> {
    let mut arguments = std::env::args_os().skip(1).map(PathBuf::from);
    let model = arguments
        .next()
        .ok_or("usage: measure MODEL_FOLDER [IMAGE_FOLDER]")?;
    let images = arguments.next().map(list).transpose()?.unwrap_or_default();
    let folder = tempfile::tempdir()?;
    let library = folder.path().canonicalize()?;
    let client = || {
        Client::new(&library, &model)
            .with_program(program())
            .with_idle_timeout(IDLE_TIMEOUT)
    };

    fill(&client(), &library)?;
    wait_until_closed(&library)?;
    println!("{VECTORS} vectors in the library");

    open_with_many(&client)?;
    println!("running programs: {}", processes(&library)?.len());
    println!("memory with the model: {}", memory(&library)?);

    let client = client();
    measure_requests("full search", 20, &PHRASES, |phrase| {
        client.search(phrase, 50, Candidates::All)?;
        Ok(())
    })?;
    let half: Vec<ItemKey> = (0..VECTORS / 2)
        .map(|number| ItemKey::from(u128::from(number).to_be_bytes()))
        .collect();
    measure_requests("search within half", 10, &PHRASES, |phrase| {
        client.search(phrase, 50, Candidates::Only(half.clone()))?;
        Ok(())
    })?;
    measure_requests("phrase vector", 20, &PHRASES, |phrase| {
        client.phrase_vector(phrase)?;
        Ok(())
    })?;
    measure_requests("long text vector", 5, &[TEXT.repeat(200)], |text| {
        client.content_vector(Content::Text {
            title: None,
            text: text.clone(),
        })?;
        Ok(())
    })?;
    println!("memory after the texts: {}", memory(&library)?);

    if !images.is_empty() {
        measure_requests("image vector", 5, &images, |image| {
            client.content_vector(Content::Image(image.clone()))?;
            Ok(())
        })?;
        println!("memory after the images: {}", memory(&library)?);
        measure_with_full_queue(&client, &images)?;
        println!("memory after the queue: {}", memory(&library)?);
    }

    measure_requests("model checksum check", 1, &[()], |()| {
        Ok(client.verify_model()?)
    })?;
    let closing_started = Instant::now();
    wait_until_closed(&library)?;
    println!(
        "closed by itself {:.1?} after the last request",
        closing_started.elapsed()
    );
    Ok(())
}

fn fill(client: &Client, library: &Path) -> MeasureResult<()> {
    client.status()?;
    let mut database = Connection::open(library.join("vetores.db"))?;
    let transaction = database.transaction()?;
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    for item in 0..VECTORS {
        let numbers: Vec<u8> = (0..DIMENSIONS)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state >> 56) as u8
            })
            .collect();
        transaction
            .prepare_cached(
                "INSERT INTO vetor (item, parte, receita, resumo, numeros)
                 VALUES (?1, 0, 3, zeroblob(32), ?2)",
            )?
            .execute(params![u128::from(item).to_be_bytes(), numbers])?;
    }
    transaction.commit()?;
    Ok(())
}

fn open_with_many(client: &(impl Fn() -> Client + Sync)) -> MeasureResult<()> {
    let start = Instant::now();
    let replies: Vec<_> = thread::scope(|threads| {
        let threads: Vec<_> = (0..CLIENTS)
            .map(|_| threads.spawn(|| client().search("cats", 50, Candidates::All)))
            .collect();
        threads
            .into_iter()
            .map(thread::ScopedJoinHandle::join)
            .collect()
    });
    for reply in replies {
        reply.map_err(|_| "a client crashed")??;
    }
    println!(
        "{CLIENTS} clients, from a closed program to the first reply: {:.0?}",
        start.elapsed()
    );
    Ok(())
}

fn measure_with_full_queue(client: &Client, images: &[PathBuf]) -> MeasureResult<()> {
    let new_items: Vec<_> = (VECTORS..)
        .zip(images.iter().cycle())
        .take(60)
        .map(|(number, image)| NewItem {
            item: ItemKey::from(u128::from(number).to_be_bytes()),
            content: Content::Image(image.clone()),
        })
        .collect();
    let start = Instant::now();
    client.index(&new_items)?;
    measure_requests("search with a full queue", 10, &PHRASES, |phrase| {
        client.search(phrase, 50, Candidates::All)?;
        Ok(())
    })?;
    while client.status()?.queued > 0 {
        thread::sleep(Duration::from_millis(20));
    }
    let each = start.elapsed() / u32::try_from(new_items.len())?;
    println!("indexing images: {each:.0?} each");
    Ok(())
}

fn measure_requests<T>(
    name: &str,
    rounds: usize,
    inputs: &[T],
    request: impl Fn(&T) -> MeasureResult<()>,
) -> MeasureResult<()> {
    let mut timings = Vec::new();
    for input in inputs.iter().cycle().take(rounds * inputs.len()) {
        thread::sleep(BETWEEN_REQUESTS);
        let start = Instant::now();
        request(input)?;
        timings.push(start.elapsed());
    }
    timings.sort_unstable();
    let percentile = |part: usize| timings[(timings.len() * part / 100).min(timings.len() - 1)];
    println!(
        "{name}: half within {:.1?}, 95% within {:.1?}, worst {:.1?} ({} requests)",
        percentile(50),
        percentile(95),
        percentile(100),
        timings.len()
    );
    Ok(())
}

fn program() -> PathBuf {
    std::env::current_exe()
        .ok()
        .as_deref()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .map(|folder| folder.join("rookery-indexer"))
        .unwrap_or_default()
}

fn list(folder: PathBuf) -> MeasureResult<Vec<PathBuf>> {
    let mut images = Vec::new();
    for entry in fs::read_dir(folder.canonicalize()?)? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "png" || extension == "jpg")
        {
            images.push(path);
        }
    }
    images.sort_unstable();
    Ok(images)
}

fn processes(library: &Path) -> MeasureResult<Vec<String>> {
    let output = Command::new("pgrep").arg("-f").arg(library).output()?;
    Ok(String::from_utf8(output.stdout)?
        .lines()
        .map(str::to_owned)
        .collect())
}

fn memory(library: &Path) -> MeasureResult<String> {
    let processes = processes(library)?;
    let process = processes.first().ok_or("the program is not running")?;
    let output = Command::new("footprint").args(["-p", process]).output()?;
    let report = String::from_utf8(output.stdout)?;
    let measurements: Vec<_> = report
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("phys_footprint"))
        .collect();
    Ok(measurements.join(", "))
}

fn wait_until_closed(library: &Path) -> MeasureResult<()> {
    while !processes(library)?.is_empty() {
        thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}
