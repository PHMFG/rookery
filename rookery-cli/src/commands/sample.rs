use std::env;
use std::path::{Path, PathBuf};

use rookery_cli::{
    Argument, Code, CommandOption, Failure, Invocation, Reply, Subcommand, format_number,
};
use rookery_store::{Author, Effect};
use serde_json::json;

use crate::AUTHOR;

const DEFAULT_ITEMS: usize = 1_000;

pub(crate) const SAMPLE: Subcommand = Subcommand {
    name: "sample",
    summary: "Cria uma biblioteca de mentira, para testar sem tocar na sua",
    arguments: &[Argument {
        name: "destino",
        required: true,
        summary: "Uma pasta vazia ou que ainda não existe",
    }],
    options: &[
        CommandOption {
            name: "items",
            value: Some("número"),
            summary: "Quantos itens criar. Sem dizer, 1.000",
        },
        CommandOption::DRY_RUN,
    ],
    examples: &["rookery sample /tmp/teste --items 5000"],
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
            &invocation.progress("Desenhando"),
        )?;
    }
    let verb = match effect {
        Effect::Apply => "Criei",
        Effect::DryRun => "Criaria",
    };
    Ok(Reply::ok(
        json!({
            "applied": effect == Effect::Apply,
            "path": destination,
            "items": items,
        }),
        format!(
            "{verb} uma biblioteca de teste com {} itens em {}",
            format_number(items),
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
                "{} já tem alguma coisa, ou fica dentro de uma biblioteca",
                destination.display()
            ),
            "escolha uma pasta vazia ou que ainda não existe",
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
