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
        let (name, _) = self.typed_name(&args);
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
        let (name, pieces) = match first.starts_with('-') {
            true => (first.clone(), 1),
            false => self.typed_name(args),
        };
        if self.is_group(&name) && rest.iter().any(|arg| arg == "--help") {
            return Ok(text(self.group_help(&name)));
        }
        let subcommand = self.find_subcommand(&name)?;
        let invocation = Invocation::parse(subcommand, args.iter().skip(pieces).cloned())
            .map_err(|failure| self.add_program_name(failure))?;
        if invocation.has("help") {
            Ok(text(self.subcommand_help(subcommand)))
        } else {
            (subcommand.run)(&invocation)
        }
    }

    fn run_help(&self, rest: &[String]) -> Result<Reply, Failure> {
        let (name, _) = self.typed_name(rest);
        if name.is_empty() {
            return Ok(self.show_help());
        }
        if self.is_group(&name) {
            return Ok(text(self.group_help(&name)));
        }
        Ok(text(self.subcommand_help(self.find_subcommand(&name)?)))
    }

    fn typed_name(&self, args: &[String]) -> (String, usize) {
        let mut words = args
            .iter()
            .skip_while(|arg| arg.starts_with('-'))
            .take_while(|arg| !arg.starts_with('-'));
        let first = words.next().cloned().unwrap_or_default();
        let Some(second) = words.next() else {
            return (first, 1);
        };
        let both = format!("{first} {second}");
        if self.is_command(&both) || self.is_group(&first) {
            (both, 2)
        } else {
            (first, 1)
        }
    }

    fn is_command(&self, name: &str) -> bool {
        self.commands
            .iter()
            .any(|subcommand| subcommand.name == name)
    }

    fn is_group(&self, name: &str) -> bool {
        !self.is_command(name) && self.group(name).next().is_some()
    }

    pub(crate) fn group<'a>(
        &self,
        name: &'a str,
    ) -> impl Iterator<Item = &Subcommand> + use<'_, 'a> {
        self.commands.iter().filter(move |subcommand| {
            subcommand
                .name
                .split_once(' ')
                .is_some_and(|(first, _)| first == name)
        })
    }

    fn show_help(&self) -> Reply {
        text(self.help())
    }

    fn find_subcommand(&self, name: &str) -> Result<&Subcommand, Failure> {
        self.commands
            .iter()
            .find(|subcommand| subcommand.name == name)
            .ok_or_else(|| {
                let first = name.split(' ').next().unwrap_or_default();
                let group: Vec<_> = self.group(first).map(|it| it.name).collect();
                let names = match group.is_empty() {
                    true => self.commands.iter().map(|it| it.name).collect(),
                    false => group,
                };
                let message = match self.is_group(name) {
                    true => format!("\"{name}\" needs one more word"),
                    false => format!("the command \"{name}\" does not exist"),
                };
                Failure::new(
                    Code::UsageError,
                    message,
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Argument, CommandOption, Program, Subcommand};
    use crate::{Code, Failure, Invocation, Reply};

    const PROGRAM: Program = Program {
        name: "tool",
        version: "1.0.0",
        summary: "A tool.",
        commands: &[
            command("list", &[]),
            command("db query", &[WHERE]),
            command("db set", &[]),
        ],
    };

    const WHERE: CommandOption = CommandOption {
        name: "where",
        value: Some("filter"),
        summary: "Only what matches",
    };

    const fn command(name: &'static str, options: &'static [CommandOption]) -> Subcommand {
        Subcommand {
            name,
            summary: "Does something",
            arguments: &[Argument {
                name: "place",
                required: false,
                summary: "Where",
            }],
            options,
            examples: &["tool db query Posters"],
            run: echo,
        }
    }

    fn echo(invocation: &Invocation) -> Result<Reply, Failure> {
        let filters: Vec<_> = invocation.values("where").collect();
        let last = invocation.value("where");
        let data = json!([invocation.argument(0), filters, last]);
        Ok(Reply::ok(data.clone(), data.to_string()))
    }

    fn answer(typed: &[&str]) -> Result<String, (Code, String, String)> {
        let args: Vec<_> = typed.iter().map(|arg| (*arg).to_owned()).collect();
        PROGRAM
            .dispatch(&args)
            .map(|reply| reply.text)
            .map_err(|failure| (failure.code, failure.message, failure.next_step))
    }

    fn refusal(typed: &[&str]) -> (Code, String, String) {
        answer(typed).unwrap_err()
    }

    #[test]
    fn a_command_of_two_words_receives_only_what_comes_after_them() {
        let text = answer(&["db", "query", "Posters"]).unwrap();
        assert_eq!(text, r#"["Posters",[],null]"#);
        let text = answer(&["list", "db"]).unwrap();
        assert_eq!(text, r#"["db",[],null]"#);
    }

    #[test]
    fn a_name_typed_in_quotes_loses_nothing_of_what_comes_after_it() {
        let text = answer(&["db query", "--where", "a=1", "Posters"]).unwrap();
        assert_eq!(text, r#"["Posters",["a=1"],"a=1"]"#);
        let help = answer(&["db query", "--help"]).unwrap();
        assert_eq!(help, answer(&["help", "db query"]).unwrap());
        let (code, _, _) = refusal(&["db set", "--where", "a"]);
        assert_eq!(code, Code::UsageError);
    }

    #[test]
    fn every_value_of_an_option_arrives_in_order() {
        let typed = ["db", "query", "--where", "a=1", "Posters", "--where=b=2"];
        let text = answer(&typed).unwrap();
        assert_eq!(text, r#"["Posters",["a=1","b=2"],"b=2"]"#);
    }

    #[test]
    fn the_first_word_alone_shows_what_comes_after_it() {
        for typed in [["db", "--help"], ["help", "db"]] {
            let help = answer(&typed).unwrap();
            assert!(help.contains("db query") && help.contains("db set"));
            assert!(!help.contains("list"));
        }
        let (code, message, next_step) = refusal(&["db"]);
        assert_eq!(code, Code::UsageError);
        assert_eq!(message, "\"db\" needs one more word");
        assert_eq!(next_step, "use one of these: db query, db set");
    }

    #[test]
    fn help_and_errors_say_the_whole_name() {
        let help = answer(&["help", "db", "query"]).unwrap();
        assert!(help.contains("Usage: tool db query [place] [options]"));
        assert_eq!(answer(&["db", "query", "--help"]).unwrap(), help);
        let (_, message, next_step) = refusal(&["db", "delete"]);
        assert_eq!(message, "the command \"db delete\" does not exist");
        assert_eq!(next_step, "use one of these: db query, db set");
        let (_, _, next_step) = refusal(&["db", "set", "--where", "a"]);
        assert_eq!(next_step, "see the options with `tool db set --help`");
        let (_, message, next_step) = refusal(&["delete", "db"]);
        assert_eq!(message, "the command \"delete\" does not exist");
        assert_eq!(next_step, "use one of these: list, db query, db set");
        let (_, message, _) = refusal(&["--json", "list"]);
        assert_eq!(message, "the command \"--json\" does not exist");
    }

    #[test]
    fn the_json_says_the_whole_name() {
        let named = |typed: &[&str]| {
            let args: Vec<_> = typed.iter().map(|arg| (*arg).to_owned()).collect();
            PROGRAM.typed_name(&args).0
        };
        assert_eq!(named(&["db", "query", "Posters"]), "db query");
        assert_eq!(named(&["db", "--json"]), "db");
        assert_eq!(named(&["--json", "list", "db"]), "list");
        assert_eq!(named(&["--version"]), "");
    }
}
