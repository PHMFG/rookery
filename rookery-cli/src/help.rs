use crate::program::{Argument, CommandOption, GLOBAL_OPTIONS, Program, Subcommand};
use crate::{Code, table};

impl Program {
    pub(crate) fn help(&self) -> String {
        let codes: Vec<_> = Code::ALL
            .iter()
            .map(|code| (code.number().to_string(), code.meaning().to_owned()))
            .collect();
        let codes: Vec<_> = codes
            .iter()
            .map(|(number, meaning)| (number.as_str(), meaning.clone()))
            .collect();
        format!(
            "{} {}\n{}\n\nUsage: {} <command> [options]\n\nCommands\n{}\n\nOptions for all commands\n{}\n\n\
             Exit codes\n{}\n\nExample\n  {}\n\nSee a command with `{} <command> --help`.",
            self.name,
            self.version,
            self.summary,
            self.name,
            commands(self.commands.iter()),
            options(&GLOBAL_OPTIONS),
            table(&codes),
            self.example(),
            self.name,
        )
    }

    fn example(&self) -> String {
        self.commands
            .iter()
            .flat_map(|subcommand| subcommand.examples)
            .next()
            .map(|example| (*example).to_owned())
            .unwrap_or_default()
    }

    pub(crate) fn group_help(&self, name: &str) -> String {
        format!(
            "Usage: {} {name} <command> [options]\n\nCommands\n{}\n\nSee a command with `{} {name} <command> --help`.",
            self.name,
            commands(self.group(name)),
            self.name,
        )
    }

    pub(crate) fn subcommand_help(&self, subcommand: &Subcommand) -> String {
        let arguments: String = subcommand.arguments.iter().map(format_argument).collect();
        let own_options = if subcommand.options.is_empty() {
            String::new()
        } else {
            format!("\n\nOptions\n{}", options(subcommand.options))
        };
        let argument_help: Vec<_> = subcommand
            .arguments
            .iter()
            .map(|argument| (argument.name, argument.summary.to_owned()))
            .collect();
        let argument_help = if argument_help.is_empty() {
            String::new()
        } else {
            format!("\n\nArguments\n{}", table(&argument_help))
        };
        format!(
            "{}\n\nUsage: {} {}{arguments} [options]{argument_help}{own_options}\n\nOptions for all commands\n{}\n\nExamples\n  {}",
            subcommand.summary,
            self.name,
            subcommand.name,
            options(&GLOBAL_OPTIONS),
            subcommand.examples.join("\n  "),
        )
    }
}

fn commands<'a>(list: impl Iterator<Item = &'a Subcommand>) -> String {
    let rows: Vec<_> = list
        .map(|subcommand| (subcommand.name, subcommand.summary.to_owned()))
        .collect();
    table(&rows)
}

fn format_argument(argument: &Argument) -> String {
    if argument.required {
        format!(" <{}>", argument.name)
    } else {
        format!(" [{}]", argument.name)
    }
}

fn options(list: &[CommandOption]) -> String {
    let formatted: Vec<_> = list
        .iter()
        .map(|option| {
            let value = option
                .value
                .map(|value| format!(" <{value}>"))
                .unwrap_or_default();
            (
                format!("--{}{value}", option.name),
                option.summary.to_owned(),
            )
        })
        .collect();
    let rows: Vec<_> = formatted
        .iter()
        .map(|(name, summary)| (name.as_str(), summary.clone()))
        .collect();
    table(&rows)
}
