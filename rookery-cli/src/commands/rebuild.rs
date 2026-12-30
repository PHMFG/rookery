use rookery_cli::{
    Argument, Code, CommandOption, Failure, Invocation, Reply, Subcommand, pluralize,
};
use rookery_store::{Author, Effect, Library, ThumbnailScope, require_known_format};
use serde_json::json;

use crate::AUTHOR;

pub(crate) const REBUILD: Subcommand = Subcommand {
    name: "rebuild",
    summary: "Rebuilds the thumbnails and the search index from the files",
    arguments: &[Argument {
        name: "part",
        required: false,
        summary: "thumbnails or index. With neither, rebuilds both",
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
                format!("cannot rebuild \"{other}\""),
                "use thumbnails, index, or nothing for both",
            ));
        }
    };
    let effect = invocation.effect();
    let folder = invocation.library()?;
    require_known_format(&folder)?;
    let mut library = Library::open(folder, Author::maintenance(AUTHOR))?.with_effect(effect);
    let thumbnails = thumbnails
        .then(|| {
            library.rebuild_thumbnails(
                ThumbnailScope::All,
                &invocation.progress("Rebuilding thumbnails"),
            )
        })
        .transpose()?;
    let index = index.then(|| library.rebuild_text_index()).transpose()?;
    let done: Vec<String> = [
        thumbnails.map(|thumbnail_count| pluralize(thumbnail_count, "thumbnail", "thumbnails")),
        index.map(|count| format!("the index of {}", pluralize(count, "item", "items"))),
    ]
    .into_iter()
    .flatten()
    .collect();
    let verb = match effect {
        Effect::Apply => "Rebuilt",
        Effect::DryRun => "Would rebuild",
    };
    Ok(Reply::ok(
        json!({
            "applied": effect == Effect::Apply,
            "thumbnails": thumbnails,
            "indexed_items": index,
        }),
        format!("{verb} {}.", done.join(" and ")),
    ))
}
