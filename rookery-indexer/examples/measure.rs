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
    "gatos",
    "um carro na rua",
    "receita de bolo de chocolate",
    "praia com coqueiros no fim da tarde",
    "programação em rust",
    "cachorro correndo na grama",
    "cartaz de feira de livros",
    "ideias para a sala de casa",
];
const TEXT: &str = "O gato dorme no sofá enquanto a chuva cai lá fora. ";

type MeasureResult<T> = Result<T, Box<dyn Error>>;

fn main() -> MeasureResult<()> {
    let mut arguments = std::env::args_os().skip(1).map(PathBuf::from);
    let model = arguments
        .next()
        .ok_or("use: medir PASTA_DO_MODELO [PASTA_DE_IMAGENS]")?;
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
    println!("{VECTORS} vetores na biblioteca");

    open_with_many(&client)?;
    println!("programas abertos: {}", processes(&library)?.len());
    println!("memória com o modelo: {}", memory(&library)?);

    let client = client();
    measure_requests("pesquisa inteira", 20, &PHRASES, |phrase| {
        client.search(phrase, 50, Candidates::All)?;
        Ok(())
    })?;
    let half: Vec<ItemKey> = (0..VECTORS / 2)
        .map(|number| ItemKey::from(u128::from(number).to_be_bytes()))
        .collect();
    measure_requests("pesquisa dentro de metade", 10, &PHRASES, |phrase| {
        client.search(phrase, 50, Candidates::Only(half.clone()))?;
        Ok(())
    })?;
    measure_requests("vetor da frase", 20, &PHRASES, |phrase| {
        client.phrase_vector(phrase)?;
        Ok(())
    })?;
    measure_requests(
        "vetor de um texto comprido",
        5,
        &[TEXT.repeat(200)],
        |text| {
            client.content_vector(Content::Text {
                title: None,
                text: text.clone(),
            })?;
            Ok(())
        },
    )?;
    println!("memória depois dos textos: {}", memory(&library)?);

    if !images.is_empty() {
        measure_requests("vetor da imagem", 5, &images, |image| {
            client.content_vector(Content::Image(image.clone()))?;
            Ok(())
        })?;
        println!("memória depois das imagens: {}", memory(&library)?);
        measure_with_full_queue(&client, &images)?;
        println!("memória depois da fila: {}", memory(&library)?);
    }

    measure_requests("conferir a soma do modelo", 1, &[()], |()| {
        Ok(client.verify_model()?)
    })?;
    let closing_started = Instant::now();
    wait_until_closed(&library)?;
    println!(
        "fechou sozinho {:.1?} depois do último pedido",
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
            .map(|_| threads.spawn(|| client().search("gatos", 50, Candidates::All)))
            .collect();
        threads
            .into_iter()
            .map(thread::ScopedJoinHandle::join)
            .collect()
    });
    for reply in replies {
        reply.map_err(|_| "um cliente caiu")??;
    }
    println!(
        "{CLIENTS} clientes, do programa fechado à primeira resposta: {:.0?}",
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
    measure_requests("pesquisa com a fila cheia", 10, &PHRASES, |phrase| {
        client.search(phrase, 50, Candidates::All)?;
        Ok(())
    })?;
    while client.status()?.queued > 0 {
        thread::sleep(Duration::from_millis(20));
    }
    let each = start.elapsed() / u32::try_from(new_items.len())?;
    println!("indexar imagens: {each:.0?} cada");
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
        "{name}: metade em {:.1?}, 95% em {:.1?}, pior {:.1?} ({} pedidos)",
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
    let process = processes.first().ok_or("o programa não está aberto")?;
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
