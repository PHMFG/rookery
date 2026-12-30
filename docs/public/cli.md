What the apps' command line tools have in common, and the `rookery` program, which takes care of the library.

# Build a CLI

Each command states its name, what it asks for, an example, and the function that does the work. Help, option parsing, JSON, and the exit code come ready made and behave the same in every app.

```no_run
use rookery_cli::{Subcommand, Failure, Invocation, Program, Reply};
use rookery_store::Reader;
use serde_json::json;

const COUNT: Subcommand = Subcommand {
    name: "count",
    summary: "Says how many items are in the library",
    arguments: &[],
    options: &[],
    examples: &["gallery count"],
    run: count,
};

fn count(invocation: &Invocation) -> Result<Reply, Failure> {
    let items = Reader::open(invocation.library()?)?.total()?;
    Ok(Reply::ok(json!({ "items": items }), format!("{items} items")))
}

fn main() -> std::process::ExitCode {
    let program = Program {
        name: "gallery",
        version: env!("CARGO_PKG_VERSION"),
        summary: "Shows the library.",
        commands: &[COUNT],
    };
    program.run(std::env::args().skip(1))
}
```

In a command, the `Invocation` arrives already parsed and checked:

| To read | Function |
| :- | :- |
| What came after the command name | `argument` |
| An option without a value, with a value, or with a number | `has`, `value`, `number` |
| Every value of an option that can repeat, in the order typed | `values` |
| Whether to write or only simulate, with `CommandOption::DRY_RUN` | `effect` |
| The library folder | `library` |
| Progress that only a person sees, never in the JSON | `progress` |

The name of a command can have two words, such as `db query`. `gallery db --help` then lists every command that starts with `db`, and what comes after the two words are the arguments.

Any option can be typed more than once. `value` and `number` read the last one. If the command accepts several, as in `--where "stars=5" --where "type=image"`, read them with `values`, and say so in the `summary` of the option.

`Reply::ok` takes the data and the text, and `with_code` changes the exit code, as in a check that found problems. To write the text, use `table`, `pluralize`, `format_number`, and `format_bytes`.

```
use rookery_cli::{pluralize, format_bytes, format_number, table};

assert_eq!(pluralize(2, "item", "items"), "2 items");
assert_eq!(format_number(100_000_u64), "100,000");
assert_eq!(format_bytes(1_500_000), "1.5 MB");
println!("{}", table(&[("Items", format_number(12_u64))]));
```

Replies use `serde_json::json!`. Add `serde_json = "1"` to `Cargo.toml`. An `Error` from the library becomes a `Failure` on its own, with `?`.

# Window and terminal in one program

An app opened from the Finder receives no arguments. Without them, open the window. With them, answer in the terminal:

```no_run
use std::process::ExitCode;

use rookery_cli::Program;

fn start(program: &Program, open_the_window: fn() -> ExitCode) -> ExitCode {
    let typed: Vec<String> = std::env::args().skip(1).collect();
    if typed.is_empty() {
        return open_the_window();
    }
    program.run(typed)
}
```

# Search from the terminal and see what is selected in the window

This is `rookery-cli/examples/shelf.rs`. `search` understands the same language as the search field and returns the name, the tags, the rating, and the path of the original file. `selected` says what the person selected in the window, so that an agent can work on it.

```no_run
use std::path::Path;
use std::process::ExitCode;

use rookery_cli::{Argument, Code, Failure, Invocation, Program, Reply, Subcommand, pluralize};
use rookery_search::parse;
use rookery_store::{Error, ItemDetails, ItemId, Library, Reader};
use serde_json::{Value, json};

const APP: &str = "shelf";
const SELECTION: &str = "selecao";

const SEARCH: Subcommand = Subcommand {
    name: "search",
    summary: "Searches by words and filters",
    arguments: &[Argument {
        name: "query",
        required: true,
        summary: "Words and filters, in quotes",
    }],
    options: &[],
    examples: &["shelf search \"cat type:image\""],
    run: run_search,
};

const SELECTED: Subcommand = Subcommand {
    name: "selected",
    summary: "Shows what is selected in the app window",
    arguments: &[],
    options: &[],
    examples: &["shelf selected --json"],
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
        let message = format!("did not understand {}", warning.source);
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
    let mut lines = vec![pluralize(all_details.len(), "item", "items")];
    lines.extend(all_details.iter().map(|details| details.name.clone()));
    Reply::ok(json!({ "items": items }), lines.join("\n"))
}

fn main() -> ExitCode {
    let program = Program {
        name: APP,
        version: env!("CARGO_PKG_VERSION"),
        summary: "Searches the library.",
        commands: &[SEARCH, SELECTED],
    };
    program.run(std::env::args().skip(1))
}
```

The window app and the command line use the same name in `Author`: that name keeps the data of each app apart. The window calls `remember_selected` when the selection changes. Wait half a second without changes before writing, because each write wakes every program that watches the library.

The path of the original is only for reading. To change the file, make a copy, change the copy, and call `replace_content`.

# Rules every tool follows

- A command never stops to ask a question.
- `--json` always answers in the same format, also when something goes wrong.
- `--dry-run` shows what the command would do and writes nothing.
- The result goes to stdout. Progress and errors go to stderr.
- The library comes from `--library`, then from `ROOKERY_LIBRARY`, then from the last one an app opened.

```json
{ "format": 1, "ok": true, "command": "count", "code": "ok", "data": { "items": 12 } }
```

```json
{
  "format": 1,
  "ok": false,
  "command": "count",
  "code": "library_not_found",
  "error": { "message": "there is no library at /x", "next": "connect the disk or choose the new folder" }
}
```

In code, `Code` gives the three columns in `number`, `name`, and `meaning`.

| Exit | `code` | When |
| :- | :- | :- |
| 0 | `ok` | It worked |
| 1 | `problems_found` | The check found problems |
| 2 | `usage` | The command or option does not exist |
| 3 | `library_not_found` | There is no library at that location |
| 4 | `library_in_use` | Another program is using the library |
| 5 | `app_too_old` | The library is newer than this program, or is still in an old format |
| 6 | `disk_full` | There is not enough space on the disk |
| 7 | `file` | A file or folder could not be used |
| 8 | `database` | The library database failed |
| 9 | `not_found` | What was asked for does not exist |
| 10 | `conflict` | The request does not fit what is already there |
| 11 | `made_by_test_version` | The library was made by a test version, before 0.3.0 |

The `format` number only changes in an announced version. New fields can appear without changing the number.

# The `rookery` program

It checks and repairs a library, and it does not come inside the apps. To install it, you need [Rust](https://rustup.rs) and Xcode:

```bash
rustup run --install 1.100.1 cargo install --locked --git https://github.com/PHMFG/rookery --tag v0.4.1 rookery-cli
```

The first part of the command downloads the right version of Rust, if it is missing. Then, with the apps closed, see what the repair would do before you repair. Without `--library`, it uses the last library an app opened:

```bash
rookery repair --library LIBRARY_FOLDER --dry-run
```

```bash
rookery repair --library LIBRARY_FOLDER
```

| Command | What it does |
| :- | :- |
| `rookery check` | Says whether everything is all right. It changes nothing and works with the apps open |
| `rookery status` | Where the library is, its size, its version, and which apps can open it |
| `rookery repair` | Repairs what the check found, with a backup first. If the database was replaced, `restored` says which backup was used. If the damaged thumbnails were kept, `thumbnails_backup` says where. `orphan_thumbnails` says where the thumbnails of photos without an original went. What could not be read comes in `skipped`, and the originals that could not be read now, with the reason, in `unreadable`. It refuses a library made or updated by a newer version, with code 5, and changes nothing |
| `rookery rebuild` | Rebuilds the thumbnails and the search index. It refuses a library made or updated by a newer version, with code 5, and changes nothing |
| `rookery backup <destination>` | Backs up the whole library |
| `rookery restore <backup>` | Goes back to a backup. It refuses a library made or updated by a newer version, with code 5, and replaces nothing |
| `rookery diagnose` | Text to paste into an issue, with nothing of yours in it |
| `rookery sample <destination>` | A made-up library, for testing |

There is only one path: `rookery check` says what it found, and each problem comes with the suggested repair.

`create_sample` is the function behind `rookery sample`, for use in tests and measurements.
