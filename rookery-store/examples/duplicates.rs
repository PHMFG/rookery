use std::error::Error;
use std::hint::black_box;
use std::process::Command;
use std::time::Instant;

use rookery_store::{Author, Library, Similarity};

fn main() -> Result<(), Box<dyn Error>> {
    let folder = std::env::args().nth(1).ok_or("give the library folder")?;
    let mut library = Library::open(&folder, Author::terminal("duplicates"))?;
    let start = Instant::now();
    let done_count = library.prepare_duplicates(&|_, _| {})?;
    println!("{done_count} signatures in {:?}", start.elapsed());
    let reader = library.reader()?;
    println!("{} items, {}", reader.total()?, memory()?);
    for _ in 0..3 {
        let start = Instant::now();
        let groups = black_box(reader.duplicates()?);
        let time = start.elapsed();
        let similar = groups
            .iter()
            .filter(|group| group.similarity == Similarity::Similar)
            .count();
        println!(
            "{similar} similar groups and {} identical groups in {time:?}, {}",
            groups.len() - similar,
            memory()?
        );
    }
    Ok(())
}

fn memory() -> Result<String, Box<dyn Error>> {
    let own_pid = std::process::id().to_string();
    let reply = Command::new("/usr/bin/footprint").arg(&own_pid).output()?;
    let text = String::from_utf8(reply.stdout)?;
    let rows: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|row| row.starts_with("phys_footprint"))
        .collect();
    Ok(rows.join(", "))
}
