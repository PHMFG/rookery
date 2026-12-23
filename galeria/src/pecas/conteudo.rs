use gpui::{
    AnyElement, App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px,
};
use rookery_tokens::{Cor, neutro, raio, texto};
use rookery_ui::{
    AmostraDeCor, AreaDeSoltar, BarraDeRolagem, Botao, BotaoDeIcone, CartaoDeItem, CartaoEmEspera,
    ComTema, Divisor, Estado, Etiqueta, Icone, Paleta, Progresso, Propriedade, Rolagem, Texto,
    Vazio, tinta,
};

use super::{com_largura, grupo, linha};

const ALTURA_DA_FOTO: f32 = 120.0;
const ALTURA_DA_AREA: f32 = 280.0;

#[derive(IntoElement)]
struct Foto;

impl RenderOnce for Foto {
    fn render(self, _janela: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .h(px(ALTURA_DA_FOTO))
            .rounded(px(raio::CONTROLE))
            .bg(tinta(neutro::N300))
    }
}

#[derive(IntoElement)]
struct Frases;

impl RenderOnce for Frases {
    fn render(self, _janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let frase = "Uma foto da gralha-azul no alto da araucária, de manhã";
        div()
            .flex()
            .flex_col()
            .child(Texto::novo("Título", texto::TITULO_MEDIO))
            .child(
                Texto::novo(frase, texto::CORPO_MEDIO)
                    .id("cortada")
                    .cortado(),
            )
            .child(
                Texto::novo(frase, texto::CORPO_MEDIO)
                    .id("no-meio")
                    .cor(tema.texto.medio)
                    .cortado_no_meio(),
            )
            .child(Divisor)
            .child(Texto::novo("Rótulo", texto::ROTULO_PEQUENO).cor(tema.texto.fraco))
    }
}

pub(super) fn itens() -> impl IntoElement {
    grupo(vec![
        linha("Texto e divisor", vec![com_largura(Frases)]),
        linha("Etiqueta", etiquetas()),
        linha("Propriedade", vec![com_largura(propriedades())]),
        linha("Cor e paleta", cores()),
        linha("Cartão de item", cartoes()),
    ])
}

pub(super) fn esperas_e_vazio() -> impl IntoElement {
    grupo(vec![
        linha("Progresso", progressos()),
        linha("Cartão em espera", esperas()),
        linha("Barra de rolagem", vec![rolagem()]),
        linha("Área de soltar", vec![area()]),
    ])
}

fn etiquetas() -> Vec<AnyElement> {
    vec![
        Etiqueta::nova("parada", "PNG").into_any_element(),
        Etiqueta::nova("filtro", "azul")
            .ao_clicar(|_, _, _| {})
            .into_any_element(),
        Etiqueta::nova("ligada", "aves")
            .estado(Estado::Ativo)
            .ao_clicar(|_, _, _| {})
            .into_any_element(),
        Etiqueta::nova("removivel", "Pantanal")
            .ao_remover(|_, _| {})
            .into_any_element(),
    ]
}

fn propriedades() -> impl IntoElement {
    div()
        .child(Propriedade::nova("medidas", "Medidas", "4032 × 3024"))
        .child(Propriedade::nova("tamanho", "Tamanho", "3,2 MB"))
        .child(Propriedade::nova(
            "origem",
            "Origem",
            "gralha-azul-no-alto-da-araucaria.heic",
        ))
}

fn cores() -> Vec<AnyElement> {
    let paleta = [0x3A5F8A, 0x9CC4E4, 0xB08A3C, 0xE8C9A8, 0x4F7A4A, 0x101010].map(Cor::hex);
    vec![
        AmostraDeCor::nova("azul", paleta[0]).into_any_element(),
        AmostraDeCor::nova("preta", paleta[5]).into_any_element(),
        com_largura(Paleta::nova("paleta", paleta)),
    ]
}

fn esperas() -> Vec<AnyElement> {
    vec![
        com_largura(CartaoEmEspera::novo("um", ALTURA_DA_FOTO).dizer("Procurando")),
        com_largura(CartaoEmEspera::novo("dois", ALTURA_DA_FOTO)),
    ]
}

fn rolagem() -> AnyElement {
    let rolagem = Rolagem {
        posicao: 40.0,
        visivel: f64::from(ALTURA_DA_FOTO),
        total: 3.0 * f64::from(ALTURA_DA_FOTO),
    };
    let lugar = div()
        .relative()
        .h(px(ALTURA_DA_FOTO))
        .child(Foto)
        .child(BarraDeRolagem::nova("barra", rolagem));
    com_largura(lugar)
}

fn progressos() -> Vec<AnyElement> {
    [0.0, 0.33, 0.66, 1.0]
        .into_iter()
        .enumerate()
        .map(|(indice, fracao)| {
            let nome = SharedString::from(format!("Exemplo {indice}"));
            Progresso::novo(("progresso", indice), nome, fracao).into_any_element()
        })
        .collect()
}

fn cartoes() -> Vec<AnyElement> {
    let acoes = |cartao: CartaoDeItem| {
        cartao
            .acao(BotaoDeIcone::novo("favorito", Icone::Estrela, "Favorito"))
            .acao(BotaoDeIcone::novo("mais", Icone::Opcoes, "Mais ações"))
    };
    vec![
        com_largura(acoes(CartaoDeItem::novo(
            "comum",
            "gralha-azul",
            "PNG",
            Foto,
        ))),
        com_largura(acoes(
            CartaoDeItem::novo("escolhido", "tuiuiú no Pantanal", "MP4", Foto)
                .selo("0:42")
                .estado(Estado::Ativo),
        )),
    ]
}

fn area() -> AnyElement {
    div()
        .w_full()
        .h(px(ALTURA_DA_AREA))
        .child(
            AreaDeSoltar::nova("area", "Soltar arquivos")
                .ao_soltar(|_, _, _| {})
                .child(
                    Vazio::novo(
                        Icone::Importar,
                        "Nenhum arquivo ainda",
                        "Solte um arquivo aqui ou escolha uma pasta.",
                    )
                    .acao(Botao::novo("escolher", "Escolher pasta")),
                ),
        )
        .into_any_element()
}
