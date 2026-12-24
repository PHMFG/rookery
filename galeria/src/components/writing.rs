use gpui::{App, AppContext, Context, Entity, IntoElement, Render, Window};
use rookery_ui::{
    NumberField, SearchBox, Select, SuggestField, SuggestFieldEvent, Suggestion, TextArea,
    TextField,
};

use super::{MOTIVO, com_largura, grupo, linha};

const AVES: [(&str, u64); 12] = [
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

pub(super) struct Escrita {
    campo: Entity<TextField>,
    sugestoes: Entity<SuggestField<usize>>,
    com_erro: Entity<TextField>,
    parado: Entity<TextField>,
    numero: Entity<NumberField>,
    busca: Entity<SearchBox>,
    seletor: Entity<Select>,
    seletor_parado: Entity<Select>,
    notas: Entity<TextArea>,
}

impl Escrita {
    pub fn nova(janela: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            campo: cx.new(|cx| TextField::new("Nome", cx).placeholder("Nome da pasta", cx)),
            sugestoes: aves(janela, cx),
            com_erro: cx.new(|cx| {
                let mut campo = TextField::new("Nome repetido", cx).with_text("Fotos", cx);
                campo.show_error(Some("Já existe uma pasta com esse nome.".into()), cx);
                campo
            }),
            parado: cx.new(|cx| {
                let mut campo = TextField::new("Nome fixo", cx).with_text("Entrada", cx);
                campo.disable("Esta pasta não muda de nome", cx);
                campo
            }),
            numero: cx.new(|cx| NumberField::new("Colunas", 4, 1..=20, janela, cx)),
            busca: cx.new(|cx| SearchBox::new("Buscar na biblioteca", cx)),
            seletor: cx.new(|cx| {
                let opcoes = ["Nome", "Data", "Tamanho", "Tipo"];
                let mut seletor = Select::new("Ordem", opcoes, cx);
                seletor.choose(Some(1), cx);
                seletor
            }),
            seletor_parado: cx.new(|cx| {
                let mut seletor = Select::new("Pasta", ["Fotos"], cx);
                seletor.disable(MOTIVO, cx);
                seletor
            }),
            notas: cx.new(|cx| {
                TextArea::new("Notas", cx)
                    .with_text("Gralha-azul no alto da araucária.\nFoto de manhã.", cx)
            }),
        }
    }
}

pub(crate) fn aves(janela: &mut Window, cx: &mut App) -> Entity<SuggestField<usize>> {
    let ave = cx.new(|cx| SuggestField::new("Ave", janela, cx).placeholder("Escreva sa", cx));
    cx.subscribe(&ave, |ave, evento, cx| {
        if let SuggestFieldEvent::Changed(pedido) = evento {
            let texto = pedido.text().to_lowercase();
            let achadas = AVES
                .iter()
                .enumerate()
                .filter(|(_, (nome, _))| {
                    !texto.is_empty() && nome.to_lowercase().starts_with(&texto)
                })
                .map(|(chave, (nome, vistas))| Suggestion::new(chave, *nome).number(*vistas));
            ave.update(cx, |ave, cx| ave.suggest(pedido, achadas, cx));
        }
    })
    .detach();
    ave
}

impl Render for Escrita {
    fn render(&mut self, _janela: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        grupo(vec![
            linha(
                "Campo",
                vec![
                    com_largura(self.campo.clone()),
                    com_largura(self.com_erro.clone()),
                    com_largura(self.parado.clone()),
                ],
            ),
            linha(
                "Campo com sugestões",
                vec![com_largura(self.sugestoes.clone())],
            ),
            linha("Área de texto", vec![com_largura(self.notas.clone())]),
            linha("Campo numérico", vec![com_largura(self.numero.clone())]),
            linha("Busca", vec![com_largura(self.busca.clone())]),
            linha(
                "Seletor",
                vec![
                    com_largura(self.seletor.clone()),
                    com_largura(self.seletor_parado.clone()),
                ],
            ),
        ])
    }
}
