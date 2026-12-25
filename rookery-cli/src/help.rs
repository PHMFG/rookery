use crate::program::{Argument, CommandOption, GLOBAL_OPTIONS, Program, Subcommand};
use crate::{Code, table};

impl Program {
    pub(crate) fn help(&self) -> String {
        let commands: Vec<_> = self
            .commands
            .iter()
            .map(|subcommand| (subcommand.name, subcommand.summary.to_owned()))
            .collect();
        let codes: Vec<_> = Code::ALL
            .iter()
            .map(|code| (code.number().to_string(), code.meaning().to_owned()))
            .collect();
        let codes: Vec<_> = codes
            .iter()
            .map(|(number, meaning)| (number.as_str(), meaning.clone()))
            .collect();
        format!(
            "{} {}\n{}\n\nUso: {} <comando> [opções]\n\nComandos\n{}\n\nOpções de todos\n{}\n\n\
             Código de saída\n{}\n\nExemplo\n  {}\n\nVeja um comando com `{} <comando> --help`.",
            self.name,
            self.version,
            self.summary,
            self.name,
            table(&commands),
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

    pub(crate) fn subcommand_help(&self, subcommand: &Subcommand) -> String {
        let arguments: String = subcommand.arguments.iter().map(format_argument).collect();
        let own_options = if subcommand.options.is_empty() {
            String::new()
        } else {
            format!("\n\nOpções\n{}", options(subcommand.options))
        };
        let argument_help: Vec<_> = subcommand
            .arguments
            .iter()
            .map(|argument| (argument.name, argument.summary.to_owned()))
            .collect();
        let argument_help = if argument_help.is_empty() {
            String::new()
        } else {
            format!("\n\nO que informar\n{}", table(&argument_help))
        };
        format!(
            "{}\n\nUso: {} {}{arguments} [opções]{argument_help}{own_options}\n\nOpções de todos\n{}\n\nExemplos\n  {}",
            subcommand.summary,
            self.name,
            subcommand.name,
            options(&GLOBAL_OPTIONS),
            subcommand.examples.join("\n  "),
        )
    }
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
