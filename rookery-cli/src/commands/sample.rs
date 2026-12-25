use std::env;
use std::path::{Path, PathBuf};

use rookery_cli::{
    Argument, Code, CommandOption, Failure, Invocation, Reply, Subcommand, pluralize,
};
use rookery_store::{Author, Effect};
use serde_json::json;

use crate::AUTHOR;

const DEFAULT_ITEMS: usize = 1_000;

pub(crate) const SAMPLE: Subcommand = Subcommand {
    name: "sample",
    summary: "Creates a sample library, so you can test without touching yours",
    arguments: &[Argument {
        name: "destination",
        required: true,
        summary: "An empty folder or one that does not exist yet",
    }],
    options: &[
        CommandOption {
            name: "items",
            value: Some("number"),
            summary: "How many items to create. The default is 1,000",
        },
        CommandOption::DRY_RUN,
    ],
    examples: &["rookery sample /tmp/test --items 5000"],
    run: run_sample,
};

fn run_sample(invocation: &Invocation) -> Result<Reply, Failure> {
    let destination = PathBuf::from(invocation.argument(0).unwrap_or_default());
    let items = invocation.number("items", DEFAULT_ITEMS)?;
    let effect = invocation.effect();
    require_free_place(&destination)?;
    if effect == Effect::Apply {
        rookery_cli::create_sample(
            &destination,
            Author::maintenance(AUTHOR),
            items,
            &invocation.progress("Drawing"),
        )?;
    }
    let verb = match effect {
        Effect::Apply => "Created",
        Effect::DryRun => "Would create",
    };
    Ok(Reply::ok(
        json!({
            "applied": effect == Effect::Apply,
            "path": destination,
            "items": items,
        }),
        format!(
            "{verb} a test library with {} in {}",
            pluralize(items, "item", "items"),
            destination.display()
        ),
    ))
}

fn require_free_place(destination: &Path) -> Result<(), Failure> {
    let occupied = destination.exists()
        && destination
            .read_dir()
            .map_or(true, |mut entries| entries.next().is_some());
    if occupied || is_inside_a_library(destination) {
        Err(Failure::new(
            Code::Conflict,
            format!(
                "{} is not empty, or is inside a library",
                destination.display()
            ),
            "choose a folder that is empty or does not exist yet",
        ))
    } else {
        Ok(())
    }
}

fn is_inside_a_library(destination: &Path) -> bool {
    let full_path = env::current_dir()
        .map_or_else(|_| destination.to_path_buf(), |here| here.join(destination));
    let existing = full_path
        .ancestors()
        .find_map(|ancestor| ancestor.canonicalize().ok());
    existing.is_some_and(|existing| {
        existing
            .ancestors()
            .any(|ancestor| ancestor.join("rookery.db").is_file())
    })
}
