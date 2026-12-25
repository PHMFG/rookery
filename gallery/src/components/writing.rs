use gpui::{App, AppContext, Context, Entity, IntoElement, Render, Window};
use rookery_ui::{
    NumberField, SearchBox, Select, SuggestField, SuggestFieldEvent, Suggestion, TextArea,
    TextField,
};

use super::{REASON, group, row, with_width};

const BIRDS: [(&str, u64); 12] = [
    ("Saffron finch", 128),
    ("Saffron toucanet", 41),
    ("Saffron-billed sparrow", 9),
    ("Sayaca tanager", 17),
    ("Sapphire-spangled emerald", 64),
    ("Sapphire quail-dove", 23),
    ("Sand martin", 86),
    ("Sanderling", 12),
    ("Savanna hawk", 7),
    ("Scarlet ibis", 31),
    ("Southern lapwing", 55),
    ("Swallow tanager", 4),
];

pub(super) struct Writing {
    field: Entity<TextField>,
    suggestions: Entity<SuggestField<usize>>,
    with_error: Entity<TextField>,
    disabled: Entity<TextField>,
    number: Entity<NumberField>,
    search_box: Entity<SearchBox>,
    select: Entity<Select>,
    disabled_select: Entity<Select>,
    notes: Entity<TextArea>,
}

impl Writing {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            field: cx.new(|cx| TextField::new("Name", cx).placeholder("Folder name", cx)),
            suggestions: bird_field(window, cx),
            with_error: cx.new(|cx| {
                let mut field = TextField::new("Repeated name", cx).with_text("Photos", cx);
                field.show_error(Some("A folder with this name already exists.".into()), cx);
                field
            }),
            disabled: cx.new(|cx| {
                let mut field = TextField::new("Fixed name", cx).with_text("Inbox", cx);
                field.disable("This folder cannot be renamed", cx);
                field
            }),
            number: cx.new(|cx| NumberField::new("Columns", 4, 1..=20, window, cx)),
            search_box: cx.new(|cx| SearchBox::new("Search the library", cx)),
            select: cx.new(|cx| {
                let options = ["Name", "Date", "Size", "Kind"];
                let mut select = Select::new("Sort by", options, cx);
                select.choose(Some(1), cx);
                select
            }),
            disabled_select: cx.new(|cx| {
                let mut select = Select::new("Folder", ["Photos"], cx);
                select.disable(REASON, cx);
                select
            }),
            notes: cx.new(|cx| {
                TextArea::new("Notes", cx).with_text(
                    "Azure jay high up in an araucaria.\nPhoto taken in the morning.",
                    cx,
                )
            }),
        }
    }
}

pub(crate) fn bird_field(window: &mut Window, cx: &mut App) -> Entity<SuggestField<usize>> {
    let bird = cx.new(|cx| SuggestField::new("Bird", window, cx).placeholder("Type sa", cx));
    cx.subscribe(&bird, |bird, event, cx| {
        if let SuggestFieldEvent::Changed(query) = event {
            let text = query.text().to_lowercase();
            let found = BIRDS
                .iter()
                .enumerate()
                .filter(|(_, (name, _))| !text.is_empty() && name.to_lowercase().starts_with(&text))
                .map(|(key, (name, sightings))| Suggestion::new(key, *name).number(*sightings));
            bird.update(cx, |bird, cx| bird.suggest(query, found, cx));
        }
    })
    .detach();
    bird
}

impl Render for Writing {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        group(vec![
            row(
                "Text field",
                vec![
                    with_width(self.field.clone()),
                    with_width(self.with_error.clone()),
                    with_width(self.disabled.clone()),
                ],
            ),
            row("Suggest field", vec![with_width(self.suggestions.clone())]),
            row("Text area", vec![with_width(self.notes.clone())]),
            row("Number field", vec![with_width(self.number.clone())]),
            row("Search box", vec![with_width(self.search_box.clone())]),
            row(
                "Select",
                vec![
                    with_width(self.select.clone()),
                    with_width(self.disabled_select.clone()),
                ],
            ),
        ])
    }
}
