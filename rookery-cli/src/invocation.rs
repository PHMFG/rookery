use std::collections::BTreeMap;
use std::env;
use std::io::{IsTerminal, Write, stderr};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rookery_store::{Effect, UserSettings};

use crate::program::{CommandOption, GLOBAL_OPTIONS, Subcommand};
use crate::{Code, Failure};

pub const LIBRARY_VARIABLE: &str = "ROOKERY_LIBRARY";
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Invocation {
    arguments: Vec<String>,
    options: BTreeMap<&'static str, Vec<String>>,
}

impl Invocation {
    pub(crate) fn parse(
        subcommand: &Subcommand,
        args: impl IntoIterator<Item = String>,
    ) -> Result<Self, Failure> {
        let mut invocation = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            if arg == "--" {
                invocation.arguments.extend(args);
                break;
            }
            let Some(option) = arg.strip_prefix("--") else {
                invocation.arguments.push(arg);
                continue;
            };
            let (name, inline_value) = match option.split_once('=') {
                Some((name, value)) => (name, Some(value.to_owned())),
                None => (option, None),
            };
            let option = find_option(subcommand, name)?;
            let value = match (option.value, inline_value) {
                (None, None) => String::new(),
                (None, Some(_)) => {
                    return Err(usage_error(
                        subcommand,
                        format!("--{name} does not take a value"),
                    ));
                }
                (Some(_), Some(value)) => value,
                (Some(value_name), None) => args.next().ok_or_else(|| {
                    usage_error(subcommand, format!("missing <{value_name}> after --{name}"))
                })?,
            };
            invocation
                .options
                .entry(option.name)
                .or_default()
                .push(value);
        }
        invocation.check_count(subcommand)?;
        Ok(invocation)
    }

    fn check_count(&self, subcommand: &Subcommand) -> Result<(), Failure> {
        if self.has("help") {
            return Ok(());
        }
        if let Some(extra) = self.arguments.get(subcommand.arguments.len()) {
            return Err(usage_error(
                subcommand,
                format!("unexpected argument \"{extra}\""),
            ));
        }
        let missing = subcommand
            .arguments
            .iter()
            .skip(self.arguments.len())
            .find(|argument| argument.required);
        match missing {
            Some(argument) => Err(usage_error(
                subcommand,
                format!("missing <{}>", argument.name),
            )),
            None => Ok(()),
        }
    }

    pub fn argument(&self, position: usize) -> Option<&str> {
        self.arguments.get(position).map(String::as_str)
    }

    pub fn has(&self, option: &str) -> bool {
        self.options.contains_key(option)
    }

    pub fn value(&self, option: &str) -> Option<&str> {
        self.values(option).last()
    }

    pub fn values(&self, option: &str) -> impl Iterator<Item = &str> {
        self.options
            .get(option)
            .into_iter()
            .flatten()
            .map(String::as_str)
    }

    pub fn number(&self, option: &str, fallback: usize) -> Result<usize, Failure> {
        self.value(option).map_or(Ok(fallback), |arg| {
            arg.parse().map_err(|_| {
                Failure::new(
                    Code::UsageError,
                    format!("--{option} needs a number, not \"{arg}\""),
                    format!("use, for example, --{option} {fallback}"),
                )
            })
        })
    }

    pub fn effect(&self) -> Effect {
        if self.has("dry-run") {
            Effect::DryRun
        } else {
            Effect::Apply
        }
    }

    pub fn library(&self) -> Result<PathBuf, Failure> {
        self.value("library")
            .map(PathBuf::from)
            .or_else(|| env::var_os(LIBRARY_VARIABLE).map(PathBuf::from))
            .or_else(|| Some(UserSettings::for_user()?.library()?.path))
            .ok_or_else(|| {
                Failure::new(
                    Code::LibraryNotFound,
                    "the location of the library is unknown",
                    "give the folder with --library <folder>",
                )
            })
    }

    pub fn progress(&self, activity: &str) -> impl Fn(usize, usize) + Sync {
        let show = !self.has("json") && stderr().is_terminal();
        let last_shown = Mutex::new(Instant::now());
        let activity = activity.to_owned();
        move |done, total| {
            if !show {
                return;
            }
            let Ok(mut last_shown) = last_shown.lock() else {
                return;
            };
            let finished = done >= total;
            if finished || last_shown.elapsed() >= PROGRESS_INTERVAL {
                *last_shown = Instant::now();
                let line_end = if finished { "\r\x1b[K" } else { "" };
                let _ = write!(stderr(), "\r{activity} {done} of {total}{line_end}");
            }
        }
    }
}

fn find_option(subcommand: &Subcommand, name: &str) -> Result<&'static CommandOption, Failure> {
    subcommand
        .options
        .iter()
        .chain(&GLOBAL_OPTIONS)
        .find(|option| option.name == name)
        .ok_or_else(|| usage_error(subcommand, format!("the option --{name} does not exist")))
}

fn usage_error(subcommand: &Subcommand, message: String) -> Failure {
    Failure::new(
        Code::UsageError,
        message,
        format!("see the options with `{} --help`", subcommand.name),
    )
}
