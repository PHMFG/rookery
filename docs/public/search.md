Understands what a person types in the search field and combines words, filters, and meaning.

```no_run
use rookery_search::parse;
use rookery_store::Reader;

# fn main() -> Result<(), rookery_store::Error> {
let reader = Reader::open("/Users/you/My Library")?;
let parsed = parse("cat type:image -tag:street color:blue", &reader.folders()?)?;
let found = reader.find(&parsed.with_words())?;
# Ok(())
# }
```

Plain words are searched for in the name, the tags, the note, and the annotations. Accents and capitalization make no difference. Quotes search for the exact phrase, and a `-` in front removes what matches.

| Filter | Also accepts | What it does |
| :- | :- | :- |
| `type:image` | | The kind: `image`, `video`, `audio`, `font`, `3d`, `document`, or `other` |
| `format:png` | `ext:` | The file extension |
| `tag:street` | | A tag, with or without accents |
| `folder:"Travel/Italy"` | | A folder and the folders inside it. The slash separates folders, or is part of the name if there is a folder named that way |
| `color:blue` | | Close to a color, by name or by code, such as `#3366ff` |
| `stars:4` | `rating:` | Four stars or more |
| `larger:2mb`, `smaller:500kb` | | File size |
| `since:2026-12`, `until:yesterday`, `date:today` | | When it was added to the library |
| `without:tag`, `without:folder` | | What is not organized yet |
| `in:trash` | | Searches the Trash |

A filter with a value that does not exist goes into `ParsedSearch::notices`, with what the person typed and the `hint` of what to type. Each app decides whether to show the hint or refuse the search. Something that looks like a filter and is not one, such as `12:30`, is searched for as text.

`with_words` builds the whole query. `filters_only` leaves the words out, so they can go to the search by meaning.

# Search by meaning too

```no_run
use rookery_search::{Unavailable, SemanticIndex, SearchMode, Search, parse, search, match_reason};
use rookery_store::{Reader, SortOrder};

fn show_results(reader: &Reader, index: &impl SemanticIndex) -> Result<(), Unavailable> {
    let parsed = parse("cat tag:street", &reader.folders()?)?;
    let options = Search {
        mode: SearchMode::Everything,
        sort: SortOrder::Newest,
        limit: 200,
        ..Search::default()
    };
    let results = search(reader, index, &parsed, &options)?;
    if let Some(reason) = results.semantic_unavailable {
        println!("{reason}");
    }
    for found in &results.matches {
        let details = reader.details(reader.item_id(found.entry.sequence)?)?;
        println!("{}: {:?}", details.name, match_reason(&details, &parsed));
    }
    Ok(())
}
```

| `SearchMode` | What it returns |
| :- | :- |
| `Text` | Only what has the words you typed |
| `Meaning` | Only what resembles the phrase, from the most similar to the least similar |
| `Everything` | First what has the words, then what resembles the phrase |

The filters apply to all three. Without the model installed, search by words still answers the same way, and `semantic_unavailable` says what was missing.

What falls below `similar` goes to `less_similar`, so the app can hide it until the person asks. What falls below `weak_similarity` does not appear.

By default, the limits are 0.14 and 0.08. In a test with 27 items and 17 phrases in Portuguese, across photos, video, 3D models, and text, 28 of the 31 right answers ranked at the top. The 0.14 cutoff returned 81% of the right ones and 0.7% of the wrong ones; the 0.08 cutoff, 94% and 5.6%. It is a small sample: tune it with your own library, using `cargo run --release -p rookery-indexer --example search -- MODEL_FOLDER FILES_FOLDER "phrase"`.

`similar` finds what resembles an item, without returning the item itself. `match_reason` says whether the reason was the name, a tag, the note, an annotation, or the content.

# Keep the index up to date

`bring_up_to_date` sends the index what still needs to be read. The first time, pass `None`. After that, pass the number it returned, and only what changed is read again.

Each item can have two readings, and the one that matches the search better counts:

| Reading | Where it comes from | When it is redone |
| :- | :- | :- |
| The appearance | The photo, a frame of the video, the rendered 3D model, the first page of the PDF | When the file changes |
| The description | The name, the tags, and the note. For PDF, TXT, and Markdown, also the beginning of the text | When one of them changes, without reading the image again |

A photo only gets a description when it has a tag or a note, because a name such as `IMG_0042` says nothing. Annotations pinned to the image are not part of the description: only search by words finds them.

```no_run
# use rookery_search::{Unavailable, SemanticIndex, bring_up_to_date};
# use rookery_store::Reader;
use std::time::Duration;

fn keep_up(reader: &Reader, index: &impl SemanticIndex) -> Result<(), Unavailable> {
    let mut watcher = reader.watcher()?;
    let mut seen = bring_up_to_date(reader, index, None)?;
    while watcher.wait(Duration::from_secs(60))? {
        seen = bring_up_to_date(reader, index, Some(seen))?;
    }
    Ok(())
}
```

`SemanticIndex` is the contract with whatever reads meanings: `search`, `similar`, `missing`, `store`, `forget`, and `forget_description`. The `Client` of `rookery-indexer` fulfills this contract. In tests, use a fake index.

```no_run
use rookery_indexer::Client;
use rookery_search::{Search, parse, search, bring_up_to_date};
use rookery_store::Reader;

# fn main() -> Result<(), Box<dyn std::error::Error>> {
let index = Client::new("/path/to/library", "/path/to/model");
let reader = Reader::open("/path/to/library")?;
bring_up_to_date(&reader, &index, None)?;
let found = search(&reader, &index, &parse("cats", &[])?, &Search::default())?;
# Ok(())
# }
```

After a restore, `bring_up_to_date` checks the whole library and reads what changed.
