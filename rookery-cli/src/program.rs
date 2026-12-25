use std::io::{Write, stderr, stdout};
use std::process::ExitCode;

use crate::{Code, Failure, Invocation, Reply};

pub(crate) const GLOBAL_OPTIONS: [CommandOption; 3] = [
    CommandOption {
        name: "library",
        value: Some("folder"),
        summary: "The library to use, if not the usual one",
    },
    CommandOption {
        name: "json",
        value: None,
        summary: "Replies in JSON, in a format that does not change",
    },
    CommandOption {
        name: "help",
        value: None,
        summary: "Shows help, with examples",
    },
];

pub struct Program {
    pub name: &'static str,
    pub version: &'static str,
    pub summary: &'static str,
    pub commands: &'static [Subcommand],
}

pub struct Subcommand {
    pub name: &'static str,
    pub summary: &'static str,
    pub arguments: &'static [Argument],
    pub options: &'static [CommandOption],
    pub examples: &'static [&'static str],
    pub run: fn(&Invocation) -> Result<Reply, Failure>,
}

pub struct Argument {
    pub name: &'static str,
    pub required: bool,
    pub summary: &'static str,
}

pub struct CommandOption {
    pub name: &'static str,
    pub value: Option<&'static str>,
    pub summary: &'static str,
}

impl CommandOption {
    pub const DRY_RUN: Self = Self {
        name: "dry-run",
        value: None,
        summary: "Shows what it would do, without changing anything",
    };
}

impl Program {
    pub fn run(&self, args: impl IntoIterator<Item = String>) -> ExitCode {
        let args: Vec<String> = args.into_iter().collect();
        let as_json = args
            .iter()
            .take_while(|arg| *arg != "--")
            .any(|arg| arg == "--json");
        let name = args
            .iter()
            .find(|arg| !arg.starts_with('-'))
            .cloned()
            .unwrap_or_default();
        let (output, error, code) = match (self.dispatch(&args), as_json) {
            (Ok(reply), true) => {
                let code = reply.code;
                (reply.to_json(&name).to_string(), String::new(), code)
            }
            (Ok(reply), false) => (reply.text, String::new(), reply.code),
            (Err(failure), true) => (
                failure.to_json(&name).to_string(),
                String::new(),
                failure.code,
            ),
            (Err(failure), false) => {
                let text = format!("{}: {}\n{}", self.name, failure.message, failure.next_step);
                (String::new(), text, failure.code)
            }
        };
        if !output.is_empty() {
            let _ = writeln!(stdout(), "{output}");
        }
        if !error.is_empty() {
            let _ = writeln!(stderr(), "{error}");
        }
        ExitCode::from(code.number())
    }

    fn dispatch(&self, args: &[String]) -> Result<Reply, Failure> {
        let Some((first, rest)) = args.split_first() else {
            return Ok(self.show_help());
        };
        match first.as_str() {
            "help" | "--help" | "-h" => return self.run_help(rest),
            "--version" | "-V" => {
                return Ok(Reply::ok(
                    serde_json::json!({ "version": self.version }),
                    format!("{} {}", self.name, self.version),
                ));
            }
            _ => {}
        }
        let subcommand = self.find_subcommand(first)?;
        let invocation = Invocation::parse(subcommand, rest.iter().cloned())
            .map_err(|failure| self.add_program_name(failure))?;
        if invocation.has("help") {
            Ok(text(self.subcommand_help(subcommand)))
        } else {
            (subcommand.run)(&invocation)
        }
    }

    fn run_help(&self, rest: &[String]) -> Result<Reply, Failure> {
        match rest.iter().find(|arg| !arg.starts_with('-')) {
            Some(name) => Ok(text(self.subcommand_help(self.find_subcommand(name)?))),
            None => Ok(self.show_help()),
        }
    }

    fn show_help(&self) -> Reply {
        text(self.help())
    }

    fn find_subcommand(&self, name: &str) -> Result<&Subcommand, Failure> {
        self.commands
            .iter()
            .find(|subcommand| subcommand.name == name)
            .ok_or_else(|| {
                let names: Vec<&str> = self
                    .commands
                    .iter()
                    .map(|subcommand| subcommand.name)
                    .collect();
                Failure::new(
                    Code::UsageError,
                    format!("the command \"{name}\" does not exist"),
                    format!("use one of these: {}", names.join(", ")),
                )
            })
    }

    fn add_program_name(&self, failure: Failure) -> Failure {
        Failure {
            next_step: failure
                .next_step
                .replacen('`', &format!("`{} ", self.name), 1),
            ..failure
        }
    }
}

fn text(help: String) -> Reply {
    Reply::ok(serde_json::json!({ "help": help }), help)
}
