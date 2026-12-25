use gpui::{App, AppContext, Context, Entity, IntoElement, Render, Window};
use rookery_ui::{
    NumberField, SearchBox, Select, SuggestField, SuggestFieldEvent, Suggestion, TextArea,
    TextField,
};

use super::{REASON, group, row, with_width};

const BIRDS: [(&str, u64); 12] = [
    ("Sabiá-laranjeira", 128),
    ("Sabiá-do-campo", 41),
    ("Sabiá-barranco", 9),
    ("Saíra-militar", 17),
    ("Saíra-sete-cores", 64),
    ("Saí-azul", 23),
    ("Sanhaço-cinzento", 86),
    ("Sanhaço-do-coqueiro", 12),
    ("Saracura-três-potes", 7),
    ("Socó-boi", 31),
    ("Suiriri", 55),
    ("Surucuá-variado", 4),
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
            field: cx.new(|cx| TextField::new("Nome", cx).placeholder("Nome da pasta", cx)),
            suggestions: bird_field(window, cx),
            with_error: cx.new(|cx| {
                let mut field = TextField::new("Nome repetido", cx).with_text("Fotos", cx);
                field.show_error(Some("Já existe uma pasta com esse nome.".into()), cx);
                field
            }),
            disabled: cx.new(|cx| {
                let mut field = TextField::new("Nome fixo", cx).with_text("Entrada", cx);
                field.disable("Esta pasta não muda de nome", cx);
                field
            }),
            number: cx.new(|cx| NumberField::new("Colunas", 4, 1..=20, window, cx)),
            search_box: cx.new(|cx| SearchBox::new("Buscar na biblioteca", cx)),
            select: cx.new(|cx| {
                let options = ["Nome", "Data", "Tamanho", "Tipo"];
                let mut select = Select::new("Ordem", options, cx);
                select.choose(Some(1), cx);
                select
            }),
            disabled_select: cx.new(|cx| {
                let mut select = Select::new("Pasta", ["Fotos"], cx);
                select.disable(REASON, cx);
                select
            }),
            notes: cx.new(|cx| {
                TextArea::new("Notas", cx)
                    .with_text("Gralha-azul no alto da araucária.\nFoto de manhã.", cx)
            }),
        }
    }
}

pub(crate) fn bird_field(window: &mut Window, cx: &mut App) -> Entity<SuggestField<usize>> {
    let bird = cx.new(|cx| SuggestField::new("Ave", window, cx).placeholder("Escreva sa", cx));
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
                "Campo",
                vec![
                    with_width(self.field.clone()),
                    with_width(self.with_error.clone()),
                    with_width(self.disabled.clone()),
                ],
            ),
            row(
                "Campo com sugestões",
                vec![with_width(self.suggestions.clone())],
            ),
            row("Área de texto", vec![with_width(self.notes.clone())]),
            row("Campo numérico", vec![with_width(self.number.clone())]),
            row("Busca", vec![with_width(self.search_box.clone())]),
            row(
                "Seletor",
                vec![
                    with_width(self.select.clone()),
                    with_width(self.disabled_select.clone()),
                ],
            ),
        ])
    }
}
