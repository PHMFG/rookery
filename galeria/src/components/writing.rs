use gpui::{App, AppContext, Context, Entity, IntoElement, Render, Window};
use rookery_ui::{
    AreaDeTexto, Busca, Campo, CampoComSugestoes, CampoNumerico, EventoDasSugestoes, Seletor,
    Sugestao,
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
    campo: Entity<Campo>,
    sugestoes: Entity<CampoComSugestoes<usize>>,
    com_erro: Entity<Campo>,
    parado: Entity<Campo>,
    numero: Entity<CampoNumerico>,
    busca: Entity<Busca>,
    seletor: Entity<Seletor>,
    seletor_parado: Entity<Seletor>,
    notas: Entity<AreaDeTexto>,
}

impl Escrita {
    pub fn nova(janela: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            campo: cx.new(|cx| Campo::novo("Nome", cx).exemplo("Nome da pasta", cx)),
            sugestoes: aves(janela, cx),
            com_erro: cx.new(|cx| {
                let mut campo = Campo::novo("Nome repetido", cx).com_texto("Fotos", cx);
                campo.mostrar_erro(Some("Já existe uma pasta com esse nome.".into()), cx);
                campo
            }),
            parado: cx.new(|cx| {
                let mut campo = Campo::novo("Nome fixo", cx).com_texto("Entrada", cx);
                campo.desativar("Esta pasta não muda de nome", cx);
                campo
            }),
            numero: cx.new(|cx| CampoNumerico::novo("Colunas", 4, 1..=20, janela, cx)),
            busca: cx.new(|cx| Busca::nova("Buscar na biblioteca", cx)),
            seletor: cx.new(|cx| {
                let opcoes = ["Nome", "Data", "Tamanho", "Tipo"];
                let mut seletor = Seletor::novo("Ordem", opcoes, cx);
                seletor.escolher(Some(1), cx);
                seletor
            }),
            seletor_parado: cx.new(|cx| {
                let mut seletor = Seletor::novo("Pasta", ["Fotos"], cx);
                seletor.desativar(MOTIVO, cx);
                seletor
            }),
            notas: cx.new(|cx| {
                AreaDeTexto::nova("Notas", cx)
                    .com_texto("Gralha-azul no alto da araucária.\nFoto de manhã.", cx)
            }),
        }
    }
}

pub(crate) fn aves(janela: &mut Window, cx: &mut App) -> Entity<CampoComSugestoes<usize>> {
    let ave = cx.new(|cx| CampoComSugestoes::novo("Ave", janela, cx).exemplo("Escreva sa", cx));
    cx.subscribe(&ave, |ave, evento, cx| {
        if let EventoDasSugestoes::Mudou(pedido) = evento {
            let texto = pedido.texto().to_lowercase();
            let achadas = AVES
                .iter()
                .enumerate()
                .filter(|(_, (nome, _))| {
                    !texto.is_empty() && nome.to_lowercase().starts_with(&texto)
                })
                .map(|(chave, (nome, vistas))| Sugestao::nova(chave, *nome).numero(*vistas));
            ave.update(cx, |ave, cx| ave.sugerir(pedido, achadas, cx));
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
