use std::path::Path;
use std::process::ExitCode;

use rookery_cli::{Argument, Code, Failure, Invocation, Program, Reply, Subcommand, pluralize};
use rookery_search::parse;
use rookery_store::{Error, ItemDetails, ItemId, Library, Reader};
use serde_json::{Value, json};

const APP: &str = "estante";
const SELECTION: &str = "selecao";

const SEARCH: Subcommand = Subcommand {
    name: "search",
    summary: "Procura por palavras e filtros",
    arguments: &[Argument {
        name: "busca",
        required: true,
        summary: "Palavras e filtros, entre aspas",
    }],
    options: &[],
    examples: &["estante search \"gato tipo:imagem\""],
    run: run_search,
};

const SELECTED: Subcommand = Subcommand {
    name: "selected",
    summary: "Mostra o que está escolhido na janela do app",
    arguments: &[],
    options: &[],
    examples: &["estante selected --json"],
    run: run_selected,
};

fn run_search(invocation: &Invocation) -> Result<Reply, Failure> {
    let query = invocation.argument(0).unwrap_or_default();
    Ok(reply(&matches(&invocation.library()?, query)?))
}

fn run_selected(invocation: &Invocation) -> Result<Reply, Failure> {
    Ok(reply(&selected(&invocation.library()?)?))
}

pub fn matches(library: &Path, query: &str) -> Result<Vec<ItemDetails>, Failure> {
    let reader = Reader::open(library)?;
    let query = parse(query, &reader.folders()?)?;
    if let Some(warning) = query.notices.first() {
        let message = format!("não entendi {}", warning.source);
        return Err(Failure::new(Code::UsageError, message, warning.hint));
    }
    reader
        .find(&query.with_words())?
        .into_iter()
        .map(|entry| Ok(reader.details(reader.item_id(entry.sequence)?)?))
        .collect()
}

pub fn remember_selected(library: &mut Library, items: &[ItemId]) -> Result<(), Error> {
    library.set_data(SELECTION, json!(items).to_string().as_bytes())
}

pub fn selected(library: &Path) -> Result<Vec<ItemDetails>, Failure> {
    let reader = Reader::open(library)?;
    let added_items = reader.data(APP, SELECTION)?.unwrap_or_default();
    let items: Vec<ItemId> = serde_json::from_slice(&added_items).unwrap_or_default();
    items
        .into_iter()
        .map(|item| reader.details(item))
        .filter(|details| !matches!(details, Err(Error::ItemNotFound)))
        .map(|details| Ok(details?))
        .collect()
}

pub fn to_json(details: &ItemDetails) -> Value {
    json!({
        "id": details.id,
        "name": details.name,
        "tags": details.tags,
        "rating": details.rating.stars(),
        "path": details.original,
    })
}

fn reply(all_details: &[ItemDetails]) -> Reply {
    let items: Vec<Value> = all_details.iter().map(to_json).collect();
    let mut lines = vec![pluralize(all_details.len(), "item", "itens")];
    lines.extend(all_details.iter().map(|details| details.name.clone()));
    Reply::ok(json!({ "items": items }), lines.join("\n"))
}

fn main() -> ExitCode {
    let program = Program {
        name: APP,
        version: env!("CARGO_PKG_VERSION"),
        summary: "Procura na biblioteca.",
        commands: &[SEARCH, SELECTED],
    };
    program.run(std::env::args().skip(1))
}
