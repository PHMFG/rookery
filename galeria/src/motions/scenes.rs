use std::time::Duration;

use gpui::{
    AnyElement, AppContext, Context, IntoElement, ParentElement, Styled, Window, div, point, px,
};
use rookery_tokens::{Brand, Color, ColorMode, neutral, radius, space, text};
use rookery_ui::{
    AnimatedList, Arc, Axis, Branch, Brood, Button, ColorSwatch, ColumnState, Connector, DropArea,
    Emphasis, EmptyState, Fold, Glyph, Icon, IconButton, ItemCard, Label, LoadState, MenuAnchor,
    MenuCommand, MenuEntry, Mosaic, MosaicEvent, Murmuration, NavItem, Notice, Notices, Palette,
    PhotoReveal, PlaceholderCard, Plate, Playback, PopupMenu, Preview, ProgressBar, PropertyRow,
    Reveal, SearchBox, SearchBoxMode, Searched, SegmentedControl, Selection, SettingRow,
    SidebarLevel, SoundBars, State, SwitchState, Tabs, TagChip, TextField, ThemeExt, TypingDots,
    ViewMode, Weave, WindowFrame, fly_to, set_brand, set_color_mode,
};

use super::photos::{Aves, CORES, Foto, Passaro};
use super::{Cena, Demonstracao, Gatilho};

const VARRER: &str = "varrer";
const IRRADIAR: &str = "irradiar";
const CONTORNAR: &str = "contornar";
const VOAR: &str = "voar";
const ANDAR: &str = "andar";
const REPETIR: &str = "repetir";

const FOTOS: usize = 18;
const BARRAS: usize = 28;
const CARREGANDO: Duration = Duration::from_millis(400);
const COLORIDA: Brand = Brand {
    accent_light: rookery_tokens::Accent {
        background: Color::hex(0x3A5F8A),
        hover: Color::hex(0x2C4A6D),
        on_accent: neutral::N0,
    },
    accent_dark: rookery_tokens::Accent {
        background: Color::hex(0x3A5F8A),
        hover: Color::hex(0x2C4A6D),
        on_accent: neutral::N0,
    },
    chrome_light: rookery_tokens::Chrome {
        background: Color::hex(0x3A5F8A),
        hover: Color::hex(0x4E719A),
        outline: Color::hex(0x3A5F8A),
        ..Brand::NEUTRAL.chrome_light
    },
    ..Brand::NEUTRAL
};
const GLIFO_NOVO: Glyph = Glyph::new([0b11011, 0b10101, 0b01110, 0b10101, 0b11011]);

type Tela<'a> = Context<'a, Demonstracao>;

fn nada(_: &mut Demonstracao, _: &mut Window, _: &mut Tela) {}

fn alternar(demonstracao: &mut Demonstracao, _: &mut Window, _: &mut Tela) {
    demonstracao.ligado = !demonstracao.ligado;
}

const fn cena(
    nome: &'static str,
    gesto: &'static str,
    gatilho: Gatilho,
    preparar: super::Preparar,
    desenhar: super::Desenhar,
) -> Cena {
    Cena {
        nome,
        gesto,
        gatilho,
        preparar,
        desenhar,
    }
}

pub(crate) const CENAS: &[Cena] = &[
    cena(
        "Varredura",
        VARRER,
        Gatilho::Mao("Passe o mouse"),
        nada,
        botoes,
    ),
    cena("Rastro", VARRER, Gatilho::Botao(alternar), nada, rastro),
    cena("Chegada", VARRER, Gatilho::Botao(carregar), nada, chegada),
    cena(
        "Farejar",
        VARRER,
        Gatilho::Botao(farejar),
        com_busca,
        farejo,
    ),
    cena(
        "Desfiar",
        VARRER,
        Gatilho::Botao(desfiar),
        com_mosaico,
        desfiado,
    ),
    cena("Voo medido", VARRER, Gatilho::Botao(nada), nada, voo),
    cena("Anoitecer", VARRER, Gatilho::Botao(anoitecer), nada, noite),
    cena("Asa", VARRER, Gatilho::Botao(alternar), nada, asa),
    cena("Tecer", VARRER, Gatilho::Botao(nada), nada, tecer),
    cena("Fio", VARRER, Gatilho::Botao(desligar), nada, fio),
    cena("Arco", VARRER, Gatilho::Botao(nada), nada, arco),
    cena("Abertura", VARRER, Gatilho::Botao(nada), nada, abertura),
    cena("Bicada", IRRADIAR, Gatilho::Mao("Clique"), nada, botoes),
    cena(
        "Desdobrar",
        IRRADIAR,
        Gatilho::Mao("Clique no botão"),
        com_menu,
        desdobrar,
    ),
    cena("Brilho", IRRADIAR, Gatilho::Botao(alternar), nada, brilho),
    cena(
        "Eco",
        IRRADIAR,
        Gatilho::Mao("Clique em uma cor"),
        nada,
        eco,
    ),
    cena("Pouso", CONTORNAR, Gatilho::Botao(alternar), nada, pouso),
    cena(
        "Alerta",
        CONTORNAR,
        Gatilho::Botao(alertar),
        com_campo,
        alerta,
    ),
    cena(
        "Ninho",
        CONTORNAR,
        Gatilho::Mao("Arraste um arquivo"),
        nada,
        ninho,
    ),
    cena(
        "Migração",
        VOAR,
        Gatilho::Botao(voar),
        com_mosaico,
        migracao,
    ),
    cena("Revoada", VOAR, Gatilho::Botao(revoar), nada, revoada),
    cena("Murmúrio", VOAR, Gatilho::Botao(gerar), gerar, murmurio),
    cena("Salto", ANDAR, Gatilho::Botao(nada), nada, salto),
    cena("Ramo", ANDAR, Gatilho::Botao(alternar), nada, ramo),
    cena(
        "Formação",
        ANDAR,
        Gatilho::Botao(formar),
        com_mosaico,
        mosaico,
    ),
    cena(
        "Mergulho",
        ANDAR,
        Gatilho::Mao("Clique duas vezes"),
        com_previa,
        mergulho,
    ),
    cena(
        "Bando",
        ANDAR,
        Gatilho::Mao("Arraste os escolhidos"),
        com_escolhidos,
        mosaico,
    ),
    cena(
        "Poleiro",
        ANDAR,
        Gatilho::Botao(avisar),
        com_avisos,
        poleiro,
    ),
    cena("Ninhada", ANDAR, Gatilho::Botao(nada), nada, ninhada),
    cena(
        "Respirar",
        REPETIR,
        Gatilho::Mao("Não para"),
        nada,
        respirar,
    ),
    cena("Canto", REPETIR, Gatilho::Mao("Não para"), cantar, canto),
    cena("Trinado", REPETIR, Gatilho::Mao("Não para"), nada, trinado),
];

fn no_meio(peca: impl IntoElement) -> AnyElement {
    div()
        .size_full()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_center()
        .content_center()
        .gap(px(space::S12))
        .p(px(space::S16))
        .child(peca)
        .into_any_element()
}

fn em_coluna(pecas: Vec<AnyElement>) -> AnyElement {
    no_meio(
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(space::S12))
            .w_full()
            .children(pecas),
    )
}

fn botoes(_: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    em_coluna(vec![
        Button::new("primario", "Importar arquivos")
            .emphasis(Emphasis::Primary)
            .into_any_element(),
        Button::new("secundario", "Exportar arquivos").into_any_element(),
        IconButton::new("ajustes", Icon::Sliders, "Ajustes").into_any_element(),
    ])
}

fn chave(ligada: bool) -> SwitchState {
    if ligada {
        SwitchState::On
    } else {
        SwitchState::Off
    }
}

fn rastro(demonstracao: &mut Demonstracao, _: &mut Window, cx: &mut Tela) -> AnyElement {
    no_meio(
        SettingRow::new("som", "Som ao importar", chave(demonstracao.ligado))
            .help("Toca quando termina.")
            .on_toggle(cx.processor(|demonstracao, nova, _, cx| {
                demonstracao.ligado = nova == SwitchState::On;
                cx.notify();
            })),
    )
}

fn carregar(demonstracao: &mut Demonstracao, _: &mut Window, cx: &mut Tela) {
    demonstracao.carga = LoadState::Loading;
    demonstracao.depois(CARREGANDO, cx, |demonstracao| {
        demonstracao.carga = LoadState::Ready;
    });
}

fn chegada(demonstracao: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    let carga = demonstracao.carga;
    let cartoes = (0..6).map(|qual| {
        div().w(px(92.0)).child(
            PhotoReveal::new(
                ("foto", qual),
                Foto::cor(qual),
                carga,
                Foto::nova(qual, 72.0),
            )
            .order(qual),
        )
    });
    let grade: Vec<_> = cartoes.collect();
    no_meio(
        div()
            .flex()
            .flex_wrap()
            .justify_center()
            .gap(px(space::S12))
            .children(grade),
    )
}

fn com_mosaico(demonstracao: &mut Demonstracao, _: &mut Window, cx: &mut Tela) {
    demonstracao.atores.mosaico = Some(cx.new(|cx| {
        let mut mosaico = Mosaic::new(Aves::novas(0..FOTOS), cx);
        mosaico.set_column_width(120.0, cx);
        mosaico
    }));
}

fn com_busca(demonstracao: &mut Demonstracao, janela: &mut Window, cx: &mut Tela) {
    com_mosaico(demonstracao, janela, cx);
    let busca = cx.new(|cx| SearchBox::new("Buscar pelo sentido", cx));
    cx.subscribe_in(
        &busca,
        janela,
        |demonstracao, _, procurou: &Searched, janela, cx| {
            if procurou.mode == SearchBoxMode::Smart && !procurou.text.is_empty() {
                demonstracao.ligado = false;
                farejar(demonstracao, janela, cx);
            }
        },
    )
    .detach();
    demonstracao.atores.busca = Some(busca);
}

fn farejo(demonstracao: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(
            div()
                .p(px(space::S12))
                .pb_0()
                .children(demonstracao.atores.busca.clone()),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .children(demonstracao.atores.mosaico.clone()),
        )
        .into_any_element()
}

fn mosaico(demonstracao: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    div()
        .size_full()
        .children(demonstracao.atores.mosaico.clone())
        .into_any_element()
}

fn mudar_mosaico(
    demonstracao: &Demonstracao,
    cx: &mut Tela,
    mudar: impl FnOnce(&mut Mosaic, &mut Context<Mosaic>),
) {
    if let Some(mosaico) = &demonstracao.atores.mosaico {
        mosaico.update(cx, mudar);
    }
}

fn farejar(demonstracao: &mut Demonstracao, janela: &mut Window, cx: &mut Tela) {
    demonstracao.ligado = !demonstracao.ligado;
    let ligado = demonstracao.ligado;
    mudar_mosaico(demonstracao, cx, |mosaico, cx| {
        if ligado {
            let combinam = Aves::novas((0..FOTOS).filter(|foto| foto % 3 == 0));
            mosaico.highlight_matches(combinam, |novo| Some(novo * 3), cx);
        } else {
            mosaico.set_source(Aves::novas(0..FOTOS), janela, cx);
        }
    });
}

fn desfiar(demonstracao: &mut Demonstracao, _: &mut Window, cx: &mut Tela) {
    let fora = demonstracao.volta;
    mudar_mosaico(demonstracao, cx, |mosaico, cx| {
        let restam = Aves::novas((0..FOTOS + fora).skip(fora));
        mosaico.remove(&Selection::only(0), restam, cx);
    });
}

fn desfiado(demonstracao: &mut Demonstracao, _: &mut Window, cx: &mut Tela) -> AnyElement {
    let tema = cx.theme();
    let nomes = ["azul", "aves", "Pantanal", "manhã", "ninho"];
    let volta = demonstracao.volta;
    let etiquetas = nomes
        .into_iter()
        .enumerate()
        .filter(|(indice, _)| *indice != 1 || volta.is_multiple_of(2))
        .fold(
            AnimatedList::new("etiquetas", Axis::Horizontal),
            |fila, (_, nome)| fila.child(nome, tema.background.control, TagChip::new(nome, nome)),
        );
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(div().p(px(space::S12)).child(etiquetas))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .children(demonstracao.atores.mosaico.clone()),
        )
        .into_any_element()
}

fn voo(demonstracao: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    let passos = [0.1, 0.45, 0.7, 1.0];
    let fracao = passos[demonstracao.volta % passos.len()];
    no_meio(ProgressBar::new("progresso", "Importando", fracao))
}

fn anoitecer(_: &mut Demonstracao, _: &mut Window, cx: &mut Tela) {
    let outro = match cx.theme().mode {
        ColorMode::Light => ColorMode::Dark,
        ColorMode::Dark => ColorMode::Light,
    };
    set_color_mode(cx, outro);
}

fn noite(_: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    em_coluna(vec![
        Label::new("A cor nova sobe pela janela inteira.", text::BODY_MEDIUM).into_any_element(),
        Button::new("botao", "Exportar arquivos").into_any_element(),
        ProgressBar::new("progresso", "Exemplo", 0.6).into_any_element(),
    ])
}

fn asa(demonstracao: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    let coluna = if demonstracao.ligado {
        ColumnState::Collapsed
    } else {
        ColumnState::Open
    };
    let cartoes = (0..4).map(|qual| {
        div()
            .flex_1()
            .rounded(px(radius::CONTROL))
            .child(Foto::nova(qual, 60.0))
    });
    let painel = div()
        .size_full()
        .flex()
        .gap(px(space::S8))
        .p(px(space::S8))
        .children(cartoes.take(2));
    WindowFrame::new(Plate::new("galeria"), painel)
        .in_sidebar(NavItem::new("tudo", Icon::Library, "Tudo").state(State::Active))
        .in_sidebar(NavItem::new("entrada", Icon::Inbox, "Entrada"))
        .sidebar_column(coluna)
        .into_any_element()
}

fn tecer(demonstracao: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    let bloco = div()
        .w(px(280.0))
        .p(px(space::S16))
        .child(Label::new("Um bloco novo na página.", text::BODY_LARGE))
        .child(Label::new(
            "O texto entra depois da trama.",
            text::BODY_MEDIUM,
        ));
    no_meio(Weave::new(("bloco", demonstracao.volta), bloco).radius(radius::FLOATING))
}

fn desligar(demonstracao: &mut Demonstracao, _: &mut Window, _: &mut Tela) {
    demonstracao.ligado = false;
}

fn nota(nome: &'static str, acesa: bool, cx: &Tela) -> gpui::Div {
    let tema = cx.theme();
    let borda = if acesa {
        tema.accent_text
    } else {
        tema.border.subtle
    };
    div()
        .absolute()
        .w(px(96.0))
        .h(px(44.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(radius::CONTROL))
        .border_2()
        .border_color(rookery_ui::to_hsla(borda))
        .bg(rookery_ui::to_hsla(tema.background.inset))
        .child(Label::new(nome, text::BODY_MEDIUM))
}

fn fio(demonstracao: &mut Demonstracao, _: &mut Window, cx: &mut Tela) -> AnyElement {
    let tela = cx.entity();
    let ligacao = Connector::new(
        ("fio", demonstracao.volta),
        point(px(120.0), px(48.0)),
        point(px(222.0), px(154.0)),
    )
    .on_touch(move |_, cx| {
        tela.update(cx, |demonstracao, cx| {
            demonstracao.ligado = true;
            cx.notify();
        });
    });
    div()
        .relative()
        .size_full()
        .child(ligacao)
        .child(nota("Gralha", true, cx).left(px(24.0)).top(px(24.0)))
        .child(
            nota("Araucária", demonstracao.ligado, cx)
                .left(px(226.0))
                .top(px(132.0)),
        )
        .into_any_element()
}

fn arco(demonstracao: &mut Demonstracao, _: &mut Window, cx: &mut Tela) -> AnyElement {
    let faixas = [
        Color::hex(0xE0B040),
        Color::hex(0x4F9A5A),
        Color::hex(0x3A5F8A),
        Color::hex(0x6A4A7A),
    ];
    div()
        .relative()
        .size_full()
        .bg(rookery_ui::to_hsla(cx.theme().chrome.background))
        .child(Arc::new(("arco", demonstracao.volta), faixas))
        .into_any_element()
}

fn abertura(demonstracao: &mut Demonstracao, _: &mut Window, cx: &mut Tela) -> AnyElement {
    let tema = cx.theme();
    let passaro = Passaro {
        cor: tema.on_accent,
        olho: tema.accent,
    };
    div()
        .size_full()
        .overflow_hidden()
        .child(div().size_full().text_size(px(20.0)).child(Reveal::new(
            ("abertura", demonstracao.volta),
            passaro,
            "oi",
        )))
        .into_any_element()
}

fn com_menu(demonstracao: &mut Demonstracao, janela: &mut Window, cx: &mut Tela) {
    com_mosaico(demonstracao, janela, cx);
    let agir = |_: &mut Window, _: &mut gpui::App| {};
    let entradas: [MenuEntry; 5] = [
        MenuCommand::new("Abrir")
            .shortcut("↩")
            .on_choose(agir)
            .into(),
        MenuCommand::new("Copiar")
            .shortcut("⌘C")
            .on_choose(agir)
            .into(),
        MenuCommand::new("Mover para")
            .icon(Icon::Folder)
            .on_choose(agir)
            .into(),
        MenuEntry::Divider,
        MenuCommand::new("Apagar")
            .icon(Icon::Trash)
            .intent(rookery_ui::Intent::Destructive)
            .on_choose(agir)
            .into(),
    ];
    demonstracao.atores.menu = Some(cx.new(|cx| PopupMenu::new("Ações", entradas, cx)));
}

fn desdobrar(demonstracao: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    let menu = demonstracao.atores.menu.iter().map(|menu| {
        let gatilho = Button::new("abrir", "Abrir menu").on_click(PopupMenu::toggler(menu));
        MenuAnchor::new(gatilho, menu)
    });
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .flex_none()
                .p(px(space::S12))
                .pb_0()
                .children(menu),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .children(demonstracao.atores.mosaico.clone()),
        )
        .into_any_element()
}

fn brilho(demonstracao: &mut Demonstracao, _: &mut Window, cx: &mut Tela) -> AnyElement {
    no_meio(
        IconButton::new("favorito", Icon::Star, "Favorito")
            .state(State::from(demonstracao.ligado))
            .sparkle()
            .on_click(cx.listener(|demonstracao, _, _, cx| {
                demonstracao.ligado = !demonstracao.ligado;
                cx.notify();
            })),
    )
}

fn eco(_: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    em_coluna(vec![
        ColorSwatch::new("amostra", CORES[1]).into_any_element(),
        Palette::new("paleta", CORES).into_any_element(),
        PropertyRow::new("medidas", "Medidas", "4032 × 3024").into_any_element(),
    ])
}

fn pouso(demonstracao: &mut Demonstracao, _: &mut Window, cx: &mut Tela) -> AnyElement {
    no_meio(
        div().w(px(180.0)).child(
            ItemCard::new("cartao", "gralha-azul.jpg", "JPG", Foto::nova(0, 120.0))
                .state(State::from(demonstracao.ligado))
                .on_choose(cx.listener(|demonstracao, _, _, cx| {
                    demonstracao.ligado = !demonstracao.ligado;
                    cx.notify();
                })),
        ),
    )
}

fn com_campo(demonstracao: &mut Demonstracao, _: &mut Window, cx: &mut Tela) {
    demonstracao.atores.campo =
        Some(cx.new(|cx| TextField::new("Nome da pasta", cx).with_text("Viagens", cx)));
}

fn alertar(demonstracao: &mut Demonstracao, _: &mut Window, cx: &mut Tela) {
    if let Some(campo) = &demonstracao.atores.campo {
        campo.update(cx, |campo, cx| {
            campo.show_error(None, cx);
            campo.show_error(Some("Já existe uma pasta com esse nome.".into()), cx);
        });
    }
}

fn alerta(demonstracao: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    no_meio(
        div()
            .w(px(260.0))
            .h(px(48.0))
            .children(demonstracao.atores.campo.clone()),
    )
}

fn ninho(_: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    div()
        .size_full()
        .p(px(space::S8))
        .child(
            DropArea::new("area", "Soltar arquivos")
                .on_drop(|_, _, _| {})
                .child(EmptyState::new(
                    Icon::Import,
                    "Nenhum arquivo ainda",
                    "Solte um arquivo aqui.",
                )),
        )
        .into_any_element()
}

fn voar(demonstracao: &mut Demonstracao, janela: &mut Window, cx: &mut Tela) {
    let mosaico = demonstracao.atores.mosaico.clone();
    if let Some(foto) = mosaico.and_then(|mosaico| mosaico.read(cx).photo(1)) {
        let cores = [foto.color(), CORES[3], CORES[5]];
        fly_to(foto.origin(), "pasta-de-viagens", cores, janela, cx);
    }
}

fn migracao(demonstracao: &mut Demonstracao, _: &mut Window, cx: &mut Tela) -> AnyElement {
    let contagem = (8 + demonstracao.volta).to_string();
    div()
        .size_full()
        .flex()
        .child(
            div()
                .flex_none()
                .w(px(132.0))
                .h_full()
                .p(px(space::S8))
                .rounded_l(px(radius::FLOATING))
                .bg(rookery_ui::to_hsla(cx.theme().chrome.background))
                .child(NavItem::new("pasta-de-viagens", Icon::Folder, "Viagens").count(contagem)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .children(demonstracao.atores.mosaico.clone()),
        )
        .into_any_element()
}

fn revoar(demonstracao: &mut Demonstracao, _: &mut Window, cx: &mut Tela) {
    demonstracao.ligado = !demonstracao.ligado;
    if demonstracao.ligado {
        set_brand(cx, COLORIDA, GLIFO_NOVO);
    } else {
        set_brand(cx, Brand::NEUTRAL, Glyph::TOWER);
    }
}

fn revoada(demonstracao: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    let nome = if demonstracao.ligado {
        "outro"
    } else {
        "galeria"
    };
    no_meio(div().w(px(184.0)).child(Plate::new(nome)))
}

fn gerar(demonstracao: &mut Demonstracao, _: &mut Window, _: &mut Tela) {
    demonstracao.carga = match demonstracao.carga {
        LoadState::Ready => LoadState::Loading,
        LoadState::Loading => LoadState::Ready,
    };
}

fn murmurio(demonstracao: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    let imagem = Foto::nova(4, 212.0).sem_canto();
    div()
        .size_full()
        .overflow_hidden()
        .child(Murmuration::new(
            "imagem",
            demonstracao.carga,
            "Passo 9 de 12",
            imagem,
        ))
        .into_any_element()
}

fn salto(demonstracao: &mut Demonstracao, _: &mut Window, cx: &mut Tela) -> AnyElement {
    let escolher = |demonstracao: &mut Demonstracao, nova, _: &mut Window, cx: &mut Tela| {
        demonstracao.volta = nova;
        cx.notify();
    };
    let escolhida = [0, 2, 1][demonstracao.volta % 3];
    em_coluna(vec![
        SegmentedControl::new("vista", "Vista", escolhida)
            .option_with_icon(Icon::Mosaic, "Mosaico")
            .option_with_icon(Icon::Grid, "Grade")
            .option_with_icon(Icon::List, "Lista")
            .on_choose(cx.processor(escolher))
            .into_any_element(),
        Tabs::new("abas", "Partes do item", escolhida)
            .tab("Geral")
            .tab("Notas")
            .tab("Histórico")
            .on_choose(cx.processor(escolher))
            .into_any_element(),
    ])
}

fn ramo(demonstracao: &mut Demonstracao, _: &mut Window, cx: &mut Tela) -> AnyElement {
    let dobra = if demonstracao.ligado {
        Fold::Open
    } else {
        Fold::Closed
    };
    let filha = |indice: usize, nome: &'static str| {
        NavItem::new(("filha", indice), Icon::Folder, nome).level(SidebarLevel::Second)
    };
    div()
        .size_full()
        .p(px(space::S8))
        .rounded(px(radius::FLOATING))
        .bg(rookery_ui::to_hsla(cx.theme().chrome.background))
        .flex()
        .flex_col()
        .gap(px(space::S2))
        .child(
            NavItem::new("viagens", Icon::Folder, "Viagens")
                .count("312")
                .on_click(cx.listener(|demonstracao, _, _, cx| {
                    demonstracao.ligado = !demonstracao.ligado;
                    cx.notify();
                })),
        )
        .child(
            Branch::new("filhas", dobra)
                .child(filha(0, "Pantanal"))
                .child(filha(1, "Serra"))
                .child(filha(2, "Litoral")),
        )
        .child(NavItem::new("trabalho", Icon::Folder, "Trabalho").count("96"))
        .into_any_element()
}

fn formar(demonstracao: &mut Demonstracao, _: &mut Window, cx: &mut Tela) {
    mudar_mosaico(demonstracao, cx, |mosaico, cx| {
        let outra = match mosaico.view() {
            ViewMode::Mosaic => ViewMode::List,
            ViewMode::Grid | ViewMode::List => ViewMode::Mosaic,
        };
        mosaico.set_view(outra, cx);
    });
}

fn com_previa(demonstracao: &mut Demonstracao, janela: &mut Window, cx: &mut Tela) {
    com_mosaico(demonstracao, janela, cx);
    let previa = cx.new(Preview::new);
    if let Some(mosaico) = &demonstracao.atores.mosaico {
        let aberta = previa.clone();
        cx.subscribe_in(mosaico, janela, move |_, mosaico, evento, janela, cx| {
            let (MosaicEvent::Opened(indice) | MosaicEvent::PreviewRequested(indice)) = evento
            else {
                return;
            };
            if let Some(foto) = mosaico.read(cx).photo(*indice) {
                aberta.update(cx, |previa, cx| previa.open(foto, janela, cx));
            }
        })
        .detach();
    }
    demonstracao.atores.previa = Some(previa);
}

fn mergulho(demonstracao: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    div()
        .size_full()
        .children(demonstracao.atores.mosaico.clone())
        .children(demonstracao.atores.previa.clone())
        .into_any_element()
}

fn com_escolhidos(demonstracao: &mut Demonstracao, janela: &mut Window, cx: &mut Tela) {
    com_mosaico(demonstracao, janela, cx);
    mudar_mosaico(demonstracao, cx, |mosaico, cx| {
        mosaico.set_selection(Selection::from_range(0..4), cx);
    });
}

fn com_avisos(demonstracao: &mut Demonstracao, _: &mut Window, cx: &mut Tela) {
    demonstracao.atores.avisos = Some(cx.new(Notices::new));
}

fn avisar(demonstracao: &mut Demonstracao, janela: &mut Window, cx: &mut Tela) {
    if let Some(avisos) = &demonstracao.atores.avisos {
        avisos.update(cx, |avisos, cx| {
            if avisos.is_open() {
                avisos.close(janela, cx);
            } else {
                let aviso = Notice::new("3 itens na lixeira.").offer("Desfazer", |_, _| {});
                avisos.show(aviso, janela, cx);
            }
        });
    }
}

fn poleiro(demonstracao: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    div()
        .relative()
        .size_full()
        .children(demonstracao.atores.avisos.clone())
        .into_any_element()
}

fn ninhada(demonstracao: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    let filhas = (0..4).map(|qual| Foto::nova(qual + demonstracao.volta, 80.0));
    no_meio(
        div()
            .w(px(280.0))
            .child(Brood::new(("ninhada", demonstracao.volta), 2).children(filhas)),
    )
}

fn respirar(_: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    let cartoes = (0..3_usize).map(|qual| {
        div().flex_1().child(
            PlaceholderCard::new(("espera", qual), 120.0).describe(if qual == 1 {
                "Procurando"
            } else {
                ""
            }),
        )
    });
    let cartoes: Vec<_> = cartoes.collect();
    no_meio(div().w_full().flex().gap(px(space::S12)).children(cartoes))
}

fn cantar(demonstracao: &mut Demonstracao, _: &mut Window, cx: &mut Tela) {
    demonstracao.volumes = volumes(0);
    cx.spawn(async move |demonstracao, cx| {
        for passo in 1.. {
            cx.background_executor()
                .timer(Duration::from_millis(180))
                .await;
            let tela_fechou = demonstracao
                .update(cx, |demonstracao, cx| {
                    demonstracao.volumes = volumes(passo);
                    cx.notify();
                })
                .is_err();
            if tela_fechou {
                return;
            }
        }
    })
    .detach();
}

fn volumes(passo: usize) -> Vec<f32> {
    (0..BARRAS)
        .map(|barra| {
            let onda = (barra as f32 * 0.7 + passo as f32 * 1.9).sin();
            let folego = (passo as f32 * 0.8 + barra as f32 * 0.13).cos();
            (0.5 + 0.35 * onda + 0.25 * folego).clamp(0.05, 1.0)
        })
        .collect()
}

fn canto(demonstracao: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    let volumes = demonstracao.volumes.clone();
    em_coluna(vec![
        SoundBars::new("tocando", "Canto da gralha", Playback::Playing, volumes)
            .time("0:42")
            .into_any_element(),
        SoundBars::new("parado", "Canto parado", Playback::Paused, self::volumes(3))
            .time("1:20")
            .into_any_element(),
    ])
}

fn trinado(_: &mut Demonstracao, _: &mut Window, _: &mut Tela) -> AnyElement {
    no_meio(TypingDots::new(
        "pensando",
        "Pensando",
        [CORES[0], CORES[3], CORES[4]],
    ))
}
