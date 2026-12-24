use std::error::Error;
use std::hint::black_box;
use std::process::Command;
use std::time::{Duration, Instant};

use rookery_store::{Error as StoreError, ItemEntry, Query, Reader, SortOrder};

const ROUNDS: usize = 9;

fn main() -> Result<(), Box<dyn Error>> {
    let folder = std::env::args()
        .nth(1)
        .ok_or("diga a pasta da biblioteca")?;
    match std::env::args().nth(2).as_deref() {
        Some("lote") => measure_memory(&folder, |reader, entries| {
            Ok(reader.names(entries.iter().map(|entry| entry.sequence))?)
        }),
        Some("fichas") => measure_memory(&folder, |reader, entries| {
            entries
                .iter()
                .map(|entry| Ok(reader.details(reader.item_id(entry.sequence)?)?))
                .collect::<Result<Vec<_>, Box<dyn Error>>>()
        }),
        _ => Ok(measure_time(&folder)?),
    }
}

fn measure_time(folder: &str) -> Result<(), StoreError> {
    let reader = Reader::open(folder)?;
    for sort in [SortOrder::Newest, SortOrder::Name] {
        let query = Query {
            sort,
            ..Query::default()
        };
        let entries = reader.find(&query)?;
        println!("{} itens, {sort:?}", entries.len());
        write("procurar", || reader.find(&query))?;
        write("nomes", || {
            reader.names(entries.iter().map(|entry| entry.sequence))
        })?;
        write("procurar_com_nomes", || reader.find_with_names(&query))?;
    }
    Ok(())
}

fn write<T>(name: &str, run: impl Fn() -> Result<T, StoreError>) -> Result<(), StoreError> {
    let mut timings = Vec::with_capacity(ROUNDS);
    for _ in 0..ROUNDS {
        let start = Instant::now();
        black_box(run()?);
        timings.push(start.elapsed());
    }
    timings.sort();
    let as_ms = |time: Duration| time.as_secs_f64() * 1000.0;
    println!(
        "{:>8.1} ms no meio, {:.1} ms o melhor: {name}",
        as_ms(timings[ROUNDS / 2]),
        as_ms(timings[0])
    );
    Ok(())
}

fn measure_memory<T>(
    folder: &str,
    read: impl Fn(&Reader, &[ItemEntry]) -> Result<T, Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let reader = Reader::open(folder)?;
    let entries = reader.find(&Query::default())?;
    let before = memory()?;
    let start = Instant::now();
    let names_read = black_box(read(&reader, &entries)?);
    let time = start.elapsed();
    let after = memory()?;
    black_box(&names_read);
    println!("{} itens em {time:?}, de {before} a {after}", entries.len());
    Ok(())
}

fn memory() -> Result<String, Box<dyn Error>> {
    let own_pid = std::process::id().to_string();
    let reply = Command::new("/usr/bin/footprint").arg(&own_pid).output()?;
    let text = String::from_utf8(reply.stdout)?;
    let row = text
        .lines()
        .find_map(|row| row.trim().strip_prefix("phys_footprint: "));
    Ok(row.ok_or("o footprint não respondeu")?.to_owned())
}
