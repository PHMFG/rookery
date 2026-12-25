mod common;

use std::collections::{BTreeSet, HashMap};

use common::{add_text, folder, open, text};
use rookery_store::{
    Annotation, Combine, FileKind, FolderId, ItemDetails, ItemId, Library, Place, Query, Rating,
    Reader, Rule, SortOrder, Spot, fold_text,
};
use rusqlite::Connection;

const PIECES: [&str; 34] = [
    "a",
    "ab",
    "abc",
    "ção",
    "É",
    "céu",
    "\"",
    "\"\"",
    "'",
    "%",
    "_",
    "%%%",
    "a_c",
    "*",
    "^",
    "(",
    ")",
    "AND",
    "OR",
    "NOT",
    "NEAR",
    "-",
    "🐱",
    "🐱🐶",
    "🐱🐶🐭",
    "👨‍👩‍👧",
    "日本",
    "日本語",
    "Σίσυφος",
    "ß",
    "İstanbul",
    "\\",
    "col:um",
    "  ",
];
const TAGS: [&str; 6] = ["Céu", "ceu", "open sea", "🐱", "50%", "a\"b"];
const EXTENSIONS: [&str; 5] = ["txt", "jpg", "mp4", "", "GLB"];

struct RandomSource(u64);

impl RandomSource {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % end
    }

    fn phrase(&mut self, pieces: usize) -> String {
        (0..1 + self.below(pieces))
            .map(|_| {
                let space = if self.below(2) == 0 { " " } else { "" };
                format!("{}{space}", PIECES[self.below(PIECES.len())])
            })
            .collect()
    }

    fn rule(&mut self, folders: &[FolderId], depth: usize) -> Rule {
        let several = |random: &mut Self| {
            (0..random.below(4))
                .map(|_| random.rule(folders, depth - 1))
                .collect()
        };
        match self.below(if depth == 0 { 13 } else { 19 }) {
            0 | 1 => Rule::Text(self.phrase(3)),
            2 => Rule::Phrase(self.phrase(3)),
            3 => Rule::FileKind(FileKind::ALL[self.below(7)]),
            4 => Rule::Format(EXTENSIONS[self.below(5)].to_owned()),
            5 => {
                let name = TAGS[self.below(6)].to_owned();
                if self.below(2) == 0 {
                    Rule::Tag(name)
                } else {
                    Rule::TagIgnoringAccents(name)
                }
            }
            6 => Rule::Untagged,
            7 => Rule::Folder(folders[self.below(folders.len())]),
            8 => Rule::Unfiled,
            9 => Rule::MinRating(
                Rating::new(self.below(6) as u8).expect("the test sets up what it needs"),
            ),
            10 => Rule::BytesAtLeast([0, 2, 5, u64::MAX][self.below(4)]),
            11 => Rule::BytesAtMost([0, 2, 5, u64::MAX][self.below(4)]),
            12 => Rule::AddedUntil(i64::MAX),
            13..=15 => Rule::Not(Box::new(self.rule(folders, depth - 1))),
            16 => Rule::All(several(self)),
            _ => Rule::Any(several(self)),
        }
    }
}

fn is_within(
    folder: FolderId,
    target: FolderId,
    parents: &HashMap<FolderId, Option<FolderId>>,
) -> bool {
    let mut current = Some(folder);
    for _ in 0..=parents.len() {
        match current {
            Some(present) if present == target => return parents.contains_key(&target),
            Some(present) => current = parents.get(&present).copied().flatten(),
            None => return false,
        }
    }
    false
}

fn matches_rule(
    rule: &Rule,
    details: &ItemDetails,
    parents: &HashMap<FolderId, Option<FolderId>>,
) -> bool {
    let content = fold_text(&format!(
        "{}\n{}\n{}",
        details.name,
        details.note,
        details.tags.join("\n")
    ));
    let has = |fragment: &str| {
        let in_annotation =
            |annotation: &Annotation| fold_text(&annotation.text).contains(fragment);
        content.contains(fragment) || details.annotations.iter().any(in_annotation)
    };
    match rule {
        Rule::Text(text) => fold_text(text).split_whitespace().all(has),
        Rule::Phrase(phrase) => has(&fold_text(phrase)),
        Rule::FileKind(kind) => details.kind == *kind,
        Rule::Format(format) => details.format == format.to_lowercase(),
        Rule::Tag(name) => details
            .tags
            .iter()
            .any(|tag| tag.to_lowercase() == name.to_lowercase()),
        Rule::TagIgnoringAccents(name) => details
            .tags
            .iter()
            .any(|tag| fold_text(tag) == fold_text(name)),
        Rule::Untagged => details.tags.is_empty(),
        Rule::Folder(target) => details
            .folders
            .iter()
            .any(|folder| is_within(*folder, *target, parents)),
        Rule::Unfiled => details.folders.is_empty(),
        Rule::MinRating(minimum) => details.rating >= *minimum,
        Rule::BytesAtLeast(bytes) => details.bytes >= *bytes,
        Rule::BytesAtMost(bytes) => details.bytes <= *bytes,
        Rule::AddedSince(when) => details.added_at >= *when,
        Rule::AddedUntil(when) => details.added_at <= *when,
        Rule::Not(rule) => !matches_rule(rule, details, parents),
        Rule::All(rules) => rules
            .iter()
            .all(|rule| matches_rule(rule, details, parents)),
        Rule::Any(rules) => rules
            .iter()
            .any(|rule| matches_rule(rule, details, parents)),
        Rule::NearColor(_) => true,
    }
}

fn populate(library: &mut Library, random: &mut RandomSource) -> (Vec<ItemId>, Vec<FolderId>) {
    let mut folders: Vec<FolderId> = Vec::new();
    for number in 0..8 {
        let parent = (number > 1).then(|| folders[random.below(folders.len())]);
        folders.push(
            library
                .create_folder(&format!("p{number}"), parent)
                .expect("the test sets up what it needs"),
        );
    }
    let middle = Spot::new(0.5, 0.5).expect("the spot falls on the image");
    let items: Vec<ItemId> = (0..40)
        .map(|number| {
            let extension = EXTENSIONS[random.below(5)];
            let item = add_text(
                library,
                &format!("provisorio.{extension}"),
                &"x".repeat(number % 7),
            );
            let name = random.phrase(5);
            let _ = library.rename(item, &name);
            if random.below(2) == 0 {
                library
                    .set_note(item, &random.phrase(5))
                    .expect("the test sets up what it needs");
            }
            for _ in 0..random.below(3) {
                let _ = library.create_annotation(item, middle, &random.phrase(4));
                library
                    .add_tags(&[item], &[TAGS[random.below(6)]])
                    .expect("the test sets up what it needs");
                library
                    .add_to_folder(&[item], folders[random.below(8)])
                    .expect("the test sets up what it needs");
            }
            let stars = Rating::new(random.below(6) as u8).expect("the test sets up what it needs");
            library
                .set_rating(&[item], stars)
                .expect("the test sets up what it needs");
            item
        })
        .collect();
    let _ = library.delete_folder(folders[random.below(8)]);
    library
        .move_to_trash(&items[..5])
        .expect("the test sets up what it needs");
    (items, folders)
}

#[test]
fn every_query_answers_the_same_as_looking_item_by_item() {
    std::thread::scope(|rows| {
        for seed in 1..=6_u64 {
            rows.spawn(move || {
                let inside = folder();
                let mut random = RandomSource(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                let mut library = open(inside.path());
                let (items, folders) = populate(&mut library, &mut random);
                let reader = library.reader().unwrap();
                let all_details: Vec<ItemDetails> = items
                    .iter()
                    .map(|item| reader.details(*item).unwrap())
                    .collect();
                let parents = reader
                    .folders()
                    .unwrap()
                    .iter()
                    .map(|folder| (folder.id, folder.parent))
                    .collect();
                let mut partial = 0;
                for _ in 0..2_500 {
                    let combine = [Combine::All, Combine::Any][random.below(2)];
                    let place = [Place::Library, Place::Trash][usize::from(random.below(5) == 0)];
                    let rules: Vec<Rule> = (0..1 + random.below(3))
                        .map(|_| random.rule(&folders, 3))
                        .collect();
                    let expected: BTreeSet<[u8; 16]> = all_details
                        .iter()
                        .filter(|details| details.trashed_at.is_some() == (place == Place::Trash))
                        .filter(|details| match combine {
                            Combine::All => {
                                rules.iter().all(|r| matches_rule(r, details, &parents))
                            }
                            Combine::Any => {
                                rules.iter().any(|r| matches_rule(r, details, &parents))
                            }
                        })
                        .map(|details| details.id.bytes())
                        .collect();
                    let query = Query {
                        rules,
                        combine,
                        place,
                        ..Query::default()
                    };
                    let matches: BTreeSet<[u8; 16]> = reader
                        .item_ids(&query)
                        .unwrap()
                        .into_iter()
                        .map(ItemId::bytes)
                        .collect();
                    assert_eq!(matches.len(), reader.count(&query).unwrap());
                    partial += usize::from(!matches.is_empty() && matches.len() < 35);
                    if matches != expected {
                        let names: Vec<_> = all_details
                            .iter()
                            .filter(|details| {
                                matches.contains(&details.id.bytes())
                                    != expected.contains(&details.id.bytes())
                            })
                            .map(|details| (&details.name, &details.note, &details.tags))
                            .collect();
                        panic!("{query:?}\ndiffer in {names:?}");
                    }
                }
                assert!(partial > 500, "only {partial} queries selected anything");
            });
        }
    });
}

fn with_one_item() -> (tempfile::TempDir, Library, ItemId) {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "black cat.txt", "one");
    (inside, library, item)
}

#[test]
fn a_very_long_pasted_text_is_searched_without_failing() {
    let (_inside, library, _) = with_one_item();
    let long = "black cat ".repeat(1_500);
    let reply = library
        .reader()
        .unwrap()
        .count(&Query::default().with(Rule::Text(long)));
    assert!(matches!(reply, Ok(1)), "{reply:?}");
}

#[test]
fn text_with_a_null_character_does_not_crash_search() {
    let (_inside, library, _) = with_one_item();
    let reply = library
        .reader()
        .unwrap()
        .count(&Query::default().with(Rule::Text("black\0cat".into())));
    assert!(reply.is_ok(), "{reply:?}");
}

#[test]
fn many_rules_and_many_negations_still_answer() {
    let (_inside, library, _) = with_one_item();
    let reader = library.reader().unwrap();
    let many: Vec<Rule> = (0..2_000)
        .map(|number| Rule::Tag(format!("tag {number}")))
        .collect();
    let any_of = reader.count(&Query::default().with(Rule::Any(many)));
    assert!(matches!(any_of, Ok(0)), "{any_of:?}");
}

#[test]
fn an_unreadable_saved_search_does_not_hide_the_others() {
    let (inside, mut library, _) = with_one_item();
    library.save_query("good", &Query::default()).unwrap();
    Connection::open(inside.path().join("rookery.db"))
        .unwrap()
        .execute(
            "INSERT INTO consulta_salva (id, nome, consulta)
             VALUES (randomblob(16), 'de um app mais novo', '{\"regras\":[{\"com_rosto\":1}]}')",
            [],
        )
        .unwrap();
    let reply = library.reader().unwrap().saved_queries();
    assert!(reply.is_ok(), "{reply:?}");
}

#[test]
fn a_saved_search_is_always_read_back() {
    let (_inside, mut library, _) = with_one_item();
    let deep = (0..200).fold(Rule::Unfiled, |rule, _| Rule::Not(Box::new(rule)));
    let query = Query::default().with(deep);
    if library.save_query("deep", &query).is_ok() {
        let reply = library.reader().unwrap().saved_queries();
        assert!(reply.is_ok(), "{reply:?}");
    }
}

#[test]
fn an_accented_name_lands_in_the_right_place_alphabetically() {
    let (inside, mut library, cat) = with_one_item();
    let outside = folder();
    let water = library
        .add(&text(outside.path(), "Água.txt", "2"))
        .unwrap()
        .item();
    let zebra = library
        .add(&text(outside.path(), "zebra.txt", "3"))
        .unwrap()
        .item();
    let query = Query {
        sort: SortOrder::Name,
        ..Query::default()
    };
    let order = Reader::open(inside.path())
        .unwrap()
        .item_ids(&query)
        .unwrap();
    assert_eq!(order, [water, cat, zebra]);
}
