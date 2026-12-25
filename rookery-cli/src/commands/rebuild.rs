use rookery_cli::{
    Argument, Code, CommandOption, Failure, Invocation, Reply, Subcommand, pluralize,
};
use rookery_store::{Author, Effect, Library, ThumbnailScope};
use serde_json::json;

use crate::AUTHOR;

pub(crate) const REBUILD: Subcommand = Subcommand {
    name: "rebuild",
    summary: "Refaz as miniaturas e o índice da pesquisa a partir dos arquivos",
    arguments: &[Argument {
        name: "parte",
        required: false,
        summary: "thumbnails ou index. Sem nada, refaz os dois",
    }],
    options: &[CommandOption::DRY_RUN],
    examples: &["rookery rebuild", "rookery rebuild index"],
    run: run_rebuild,
};

fn run_rebuild(invocation: &Invocation) -> Result<Reply, Failure> {
    let (thumbnails, index) = match invocation.argument(0) {
        None => (true, true),
        Some("thumbnails") => (true, false),
        Some("index") => (false, true),
        Some(other) => {
            return Err(Failure::new(
                Code::UsageError,
                format!("não sei refazer \"{other}\""),
                "use thumbnails, index ou nada, para os dois",
            ));
        }
    };
    let effect = invocation.effect();
    let mut library =
        Library::open(invocation.library()?, Author::maintenance(AUTHOR))?.with_effect(effect);
    let thumbnails = thumbnails
        .then(|| {
            library.rebuild_thumbnails(
                ThumbnailScope::All,
                &invocation.progress("Refazendo miniaturas"),
            )
        })
        .transpose()?;
    let index = index.then(|| library.rebuild_text_index()).transpose()?;
    let done: Vec<String> = [
        thumbnails.map(|thumbnail_count| pluralize(thumbnail_count, "miniatura", "miniaturas")),
        index.map(|count| format!("o índice de {}", pluralize(count, "item", "itens"))),
    ]
    .into_iter()
    .flatten()
    .collect();
    let verb = match effect {
        Effect::Apply => "Refiz",
        Effect::DryRun => "Refaria",
    };
    Ok(Reply::ok(
        json!({
            "applied": effect == Effect::Apply,
            "thumbnails": thumbnails,
            "indexed_items": index,
        }),
        format!("{verb} {}.", done.join(" e ")),
    ))
}
