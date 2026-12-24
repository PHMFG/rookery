use std::time::{Duration, Instant};

use rookery_store::{
    Author, CheckDepth, Error, FileKind, ItemId, Library, Query, Rating, Rule, SortOrder,
    ThumbnailScope, check,
};

const ROUNDS: u32 = 15;

fn main() -> Result<(), Error> {
    let folder = std::env::args().nth(1).unwrap_or_default();
    let start = Instant::now();
    let mut library = Library::open(&folder, Author::terminal("tempos"))?;
    write("abrir", start.elapsed());
    let reader = library.reader()?;
    println!("{} itens", reader.total()?);
    let items = reader.item_ids(&Query::default())?;
    let prepare = Instant::now();
    if reader.tags()?.is_empty() {
        let done_count = library.rebuild_thumbnails(ThumbnailScope::All, &|_, _| {})?;
        write(
            &format!("refazer {done_count} miniaturas"),
            prepare.elapsed(),
        );
        for (number, part) in items.chunks(items.len() / 20 + 1).enumerate() {
            let start = Instant::now();
            library.add_tags(part, &[&format!("etiqueta {number}"), "todas"])?;
            write(&format!("etiquetar {} itens", part.len()), start.elapsed());
        }
    }
    let note = Rating::new(4).unwrap_or(Rating::MAX);
    library.set_rating(&items[..items.len() / 10], note)?;
    let undo = Instant::now();
    library.undo()?;
    write("desfazer 10 mil avaliações", undo.elapsed());
    library.redo()?;
    measure_new_names(&mut library, &items[..items.len() / 10])?;
    let reader = library.reader()?;
    let cases = [
        ("tudo", vec![]),
        ("texto: 04", vec![Rule::Text("04".into())]),
        ("texto: 042", vec![Rule::Text("042".into())]),
        ("texto: etiqueta", vec![Rule::Text("etiqueta".into())]),
        ("texto: jpg 12", vec![Rule::Text("jpg 12".into())]),
        ("etiqueta", vec![Rule::Tag("etiqueta 3".into())]),
        ("cor", vec![Rule::NearColor([30, 60, 220])]),
        (
            "tipo, cor, avaliação e texto",
            vec![
                Rule::FileKind(FileKind::Image),
                Rule::NearColor([30, 60, 220]),
                Rule::MinRating(Rating::MAX),
                Rule::Text("jpg".into()),
            ],
        ),
    ];
    for (name, rules) in cases {
        for sort in [SortOrder::Newest, SortOrder::Name] {
            let query = Query {
                rules: rules.clone(),
                sort,
                ..Query::default()
            };
            let mut timings = Vec::new();
            let mut matches = 0;
            for _ in 0..ROUNDS {
                let start = Instant::now();
                matches = reader.find(&query)?.len();
                timings.push(start.elapsed());
            }
            timings.sort();
            write(
                &format!("{name} ({sort:?}, {matches})"),
                timings[timings.len() / 2],
            );
        }
    }
    drop((reader, library));
    for depth in [CheckDepth::Quick, CheckDepth::Full] {
        let start = Instant::now();
        let report = check(folder.as_ref(), depth, &|_, _| {})?;
        write(
            &format!("conferir {depth:?}, {} problemas", report.problems.len()),
            start.elapsed(),
        );
    }
    Ok(())
}

fn measure_new_names(library: &mut Library, items: &[ItemId]) -> Result<(), Error> {
    let names: Vec<_> = items
        .iter()
        .zip(1..)
        .map(|(item, number)| (*item, format!("Viagem {number:05}.jpg")))
        .collect();
    let rename = Instant::now();
    library.rename_many(&names)?;
    write(&format!("renomear {} itens", names.len()), rename.elapsed());
    let undo = Instant::now();
    library.undo()?;
    write(&format!("desfazer {} nomes", names.len()), undo.elapsed());
    Ok(())
}

fn write(name: &str, time: Duration) {
    println!("{:>9.1} ms  {name}", time.as_secs_f64() * 1000.0);
}
