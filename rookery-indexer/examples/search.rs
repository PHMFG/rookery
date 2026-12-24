use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use rookery_indexer::Client;
use rookery_search::{Search, SearchMode, bring_up_to_date, parse, search};
use rookery_store::{Author, Library};

const SHOWN: usize = 5;

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let usage = "use: procurar PASTA_DO_MODELO PASTA_DE_ARQUIVOS FRASES";
    let model = PathBuf::from(arguments.next().ok_or(usage)?);
    let files = PathBuf::from(arguments.next().ok_or(usage)?);
    let folder = tempfile::tempdir()?;
    let library = folder.path().canonicalize()?.join("biblioteca");
    let index = Client::new(&library, model).with_program(program());
    let mut library = Library::open_or_create(&library, Author::terminal("procurar"))?;
    for file in fs::read_dir(files)? {
        library.add(&file?.path())?;
    }
    let reader = library.reader()?;
    bring_up_to_date(&reader, &index, None)?;
    while index.status()?.queued > 0 {
        thread::sleep(Duration::from_millis(50));
    }
    println!("{:?}", index.status()?);
    let options = Search {
        mode: SearchMode::Meaning,
        similar: 0.0,
        ..Search::default()
    };
    for phrase in arguments {
        let results = search(&reader, &index, &parse(&phrase, &[])?, &options)?;
        println!("{phrase}");
        for hit in results.matches.iter().take(SHOWN) {
            let tensor_info = reader.details(reader.item_id(hit.entry.sequence)?)?;
            println!(
                "    {:.3}  {}",
                hit.similarity.unwrap_or(0.0),
                tensor_info.name
            );
        }
    }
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
