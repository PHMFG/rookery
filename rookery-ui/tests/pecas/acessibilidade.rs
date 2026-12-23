use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext, Entity, IntoElement, ParentElement, Render, Styled,
    TestAppContext, VisualTestContext, Window, div, px,
};
use rookery_tokens::neutro;
use rookery_ui::{
    Abas, Acervo, AreaDeSoltar, Aviso, Avisos, Botao, BotaoDeIcone, Busca, Campo, CampoNumerico,
    CartaoDeItem, Chave, ComMenu, Dialogo, Divisor, Etiqueta, Icone, Interruptor, ItemDeMenu,
    ItemDeNavegacao, LinhaDeAjuste, MarcaDeSelecao, Marcacao, Menu, Moldura, Mosaico, Placa,
    Progresso, Propriedade, Quadro, Segmentado, Seletor, SuperficieFlutuante, Texto, TituloDeGrupo,
    Trilha, Vazio,
};

use crate::apoio::{No, arvore, montar, teclar};

type Desenho = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type Preparo = fn(&mut Window, &mut App) -> Desenho;

struct Exame {
    peca: &'static str,
    preparo: Preparo,
    paradas: &'static [(&'static str, &'static str)],
}

fn fixa<E: IntoElement>(desenho: impl Fn() -> E + 'static) -> Desenho {
    Box::new(move |_, _| div().w(px(400.0)).child(desenho()).into_any_element())
}

fn viva<V: Render + 'static>(peca: Entity<V>) -> Desenho {
    fixa(move || peca.clone())
}

const EXAMES: &[Exame] = &[
    Exame {
        peca: "Botao",
        preparo: |_, _| fixa(|| Botao::novo("b", "Importar").ao_clicar(|_, _, _| {})),
        paradas: &[("Button", "Importar")],
    },
    Exame {
        peca: "BotaoDeIcone",
        preparo: |_, _| fixa(|| BotaoDeIcone::novo("b", Icone::Mais, "Nova pasta")),
        paradas: &[("Button", "Nova pasta")],
    },
    Exame {
        peca: "Campo",
        preparo: |_, cx| viva(cx.new(|cx| Campo::novo("Nome", cx))),
        paradas: &[("TextInput", "Nome")],
    },
    Exame {
        peca: "CampoNumerico",
        preparo: |janela, cx| {
            viva(cx.new(|cx| CampoNumerico::novo("Colunas", 4, 1..=9, janela, cx)))
        },
        paradas: &[("NumberInput", "Colunas")],
    },
    Exame {
        peca: "Busca",
        preparo: |_, cx| viva(cx.new(|cx| Busca::nova("Buscar na biblioteca", cx))),
        paradas: &[("SearchInput", "Buscar"), ("Button", "Busca inteligente")],
    },
    Exame {
        peca: "Menu e ComMenu",
        preparo: |_, cx| {
            let menu = cx.new(|cx| Menu::novo("Ações", [ItemDeMenu::novo("Abrir").into()], cx));
            fixa(move || {
                let gatilho = BotaoDeIcone::novo("m", Icone::Opcoes, "Mais ações")
                    .ao_clicar(Menu::alternador(&menu));
                ComMenu::novo(gatilho, &menu)
            })
        },
        paradas: &[("Button", "Mais ações")],
    },
    Exame {
        peca: "Seletor",
        preparo: |_, cx| viva(cx.new(|cx| Seletor::novo("Ordem", ["Nome", "Data"], cx))),
        paradas: &[("ComboBox", "Ordem")],
    },
    Exame {
        peca: "Segmentado",
        preparo: |_, _| {
            fixa(|| {
                Segmentado::novo("s", "Vista", 1)
                    .opcao_com_icone(Icone::Mosaico, "Mosaico")
                    .opcao_com_icone(Icone::Lista, "Lista")
                    .ao_escolher(|_, _, _| {})
            })
        },
        paradas: &[("RadioButton", "Lista")],
    },
    Exame {
        peca: "Abas",
        preparo: |_, _| {
            fixa(|| {
                Abas::novas("a", "Partes", 0)
                    .aba("Geral")
                    .aba("Notas")
                    .ao_escolher(|_, _, _| {})
            })
        },
        paradas: &[("Tab", "Geral")],
    },
    Exame {
        peca: "Interruptor",
        preparo: |_, _| {
            fixa(|| Interruptor::novo("i", "Som", Chave::Ligada).ao_trocar(|_, _, _| {}))
        },
        paradas: &[("Switch", "Som")],
    },
    Exame {
        peca: "LinhaDeAjuste",
        preparo: |_, _| {
            fixa(|| LinhaDeAjuste::nova("l", "Som", Chave::Ligada).ao_trocar(|_, _, _| {}))
        },
        paradas: &[("Switch", "Som")],
    },
    Exame {
        peca: "MarcaDeSelecao",
        preparo: |_, _| {
            fixa(|| MarcaDeSelecao::nova("m", "Todos", Marcacao::Parcial).ao_marcar(|_, _, _| {}))
        },
        paradas: &[("CheckBox", "Todos")],
    },
    Exame {
        peca: "Etiqueta",
        preparo: |_, _| {
            fixa(|| {
                Etiqueta::nova("e", "azul")
                    .ao_clicar(|_, _, _| {})
                    .ao_remover(|_, _| {})
            })
        },
        paradas: &[("Button", "azul"), ("Button", "Tirar azul")],
    },
    Exame {
        peca: "ItemDeNavegacao",
        preparo: |_, _| {
            fixa(|| {
                ItemDeNavegacao::novo("n", Icone::Pasta, "Fotos")
                    .contagem("12")
                    .ao_clicar(|_, _, _| {})
                    .ao_receber(|_, _, _| {})
            })
        },
        paradas: &[("Button", "Fotos")],
    },
    Exame {
        peca: "Trilha",
        preparo: |_, _| fixa(|| Trilha::nova("t", "Agosto").anterior("Fotos", |_, _| {})),
        paradas: &[("Link", "Fotos")],
    },
    Exame {
        peca: "Propriedade",
        preparo: |_, _| fixa(|| Propriedade::nova("p", "Formato", "PNG")),
        paradas: &[("Button", "Copiar Formato")],
    },
    Exame {
        peca: "CartaoDeItem",
        preparo: |_, _| {
            fixa(|| {
                CartaoDeItem::novo("c", "gralha", "PNG", div().h(px(80.0)))
                    .ao_abrir(|_, _| {})
                    .ao_escolher(|_, _, _| {})
            })
        },
        paradas: &[("ListItem", "gralha, PNG")],
    },
    Exame {
        peca: "Mosaico",
        preparo: |_, cx| {
            let mosaico = cx.new(|cx| Mosaico::novo(Arc::new(Tres), cx));
            Box::new(move |_, _| {
                div()
                    .size(px(400.0))
                    .child(mosaico.clone())
                    .into_any_element()
            })
        },
        paradas: &[("ListBoxOption", "Item 1")],
    },
    Exame {
        peca: "Avisos",
        preparo: |janela, cx| {
            let avisos = cx.new(Avisos::novos);
            avisos.update(cx, |avisos, cx| {
                let aviso = Aviso::novo("Item apagado").oferecer("Desfazer", |_, _| {});
                avisos.mostrar(aviso, janela, cx);
            });
            viva(avisos)
        },
        paradas: &[("Button", "Desfazer")],
    },
    Exame {
        peca: "Dialogo",
        preparo: |janela, cx| {
            let dialogo = cx.new(|cx| Dialogo::novo("Apagar?", "Não volta.", "Apagar", cx));
            dialogo.update(cx, |dialogo, cx| dialogo.abrir(janela, cx));
            viva(dialogo)
        },
        paradas: &[("Button", "Cancelar"), ("Button", "Apagar")],
    },
    Exame {
        peca: "AreaDeSoltar e Vazio",
        preparo: |_, _| {
            fixa(|| {
                AreaDeSoltar::nova("a", "Soltar arquivos")
                    .ao_soltar(|_, _, _| {})
                    .child(
                        Vazio::novo(Icone::Importar, "Nada aqui ainda", "Solte um arquivo.")
                            .acao(Botao::novo("b", "Importar")),
                    )
            })
        },
        paradas: &[("Button", "Importar")],
    },
    Exame {
        peca: "Moldura e Placa",
        preparo: |_, _| {
            fixa(|| {
                let placa = Placa::nova("galeria").acao(BotaoDeIcone::novo(
                    "nova",
                    Icone::Mais,
                    "Nova janela",
                ));
                Moldura::nova(placa, Botao::novo("p", "No painel"))
                    .na_barra(ItemDeNavegacao::novo("n", Icone::Biblioteca, "Biblioteca"))
                    .ferramenta(Botao::novo("f", "Nas ferramentas"))
                    .inspetor(Propriedade::nova("i", "Formato", "PNG"))
            })
        },
        paradas: &[
            ("Button", "Nova janela"),
            ("Button", "Biblioteca"),
            ("Button", "Nas ferramentas"),
            ("Button", "No painel"),
            ("Button", "Copiar Formato"),
        ],
    },
    Exame {
        peca: "Texto, TituloDeGrupo, Progresso, Divisor, SuperficieFlutuante",
        preparo: |_, _| {
            fixa(|| {
                div()
                    .child(Texto::novo("Uma frase", rookery_tokens::texto::CORPO_MEDIO))
                    .child(TituloDeGrupo::novo("Pastas"))
                    .child(Progresso::novo("p", "Importando", 0.4))
                    .child(Divisor)
                    .child(SuperficieFlutuante::nova())
                    .child(Etiqueta::nova("e", "azul"))
                    .child(Botao::novo("d", "Exportar").desativado("Nada escolhido"))
            })
        },
        paradas: &[],
    },
];

struct Tres;

impl Acervo for Tres {
    fn total(&self) -> usize {
        3
    }

    fn quadro(&self, _indice: usize) -> Quadro {
        Quadro {
            largura: 1.0,
            altura: 1.0,
            cor: neutro::N300,
        }
    }

    fn miniatura(&self, _indice: usize) -> Option<Vec<u8>> {
        None
    }
}

fn paradas_do_tab(cx: &mut VisualTestContext) -> Vec<No> {
    let mut focos = Vec::new();
    let mut paradas = Vec::new();
    loop {
        teclar(cx, "tab");
        let Some(foco) = cx.update(|janela, cx| janela.focused(cx)) else {
            return paradas;
        };
        if focos.contains(&foco) {
            return paradas;
        }
        focos.push(foco);
        paradas.push(arvore(cx).em_foco());
    }
}

fn examinar(exame: &Exame, cx: &mut TestAppContext) {
    let preparo = exame.preparo;
    let cx = montar(cx, |janela, cx| preparo(janela, cx));
    let paradas = paradas_do_tab(cx);
    let achadas: Vec<(&str, &str)> = paradas.iter().map(|no| (no.papel(), no.nome())).collect();
    assert_eq!(achadas, exame.paradas, "paradas do Tab em {}", exame.peca);
    for no in arvore(cx).nos() {
        assert!(
            !no.interativo() || (!no.nome().is_empty() && no.papel() != "Unknown"),
            "{}: {no:?} aceita ação sem dizer papel e nome",
            exame.peca
        );
    }
}

#[test]
fn toda_peca_interativa_tem_papel_nome_e_parada_de_teclado() {
    for exame in EXAMES {
        let mut cx = TestAppContext::single();
        examinar(exame, &mut cx);
        cx.quit();
    }
}

const NAO_SAO_PECAS: &[&str] = &[
    "Acervo",
    "Aviso",
    "Chave",
    "ComTema",
    "Contagem",
    "Destaque",
    "Dica",
    "Disposicao",
    "Entrada",
    "Escolheu",
    "Estado",
    "EventoDoCampo",
    "EventoDoMosaico",
    "Glifo",
    "Icone",
    "ItemDeMenu",
    "ItensArrastados",
    "Lugar",
    "Marcacao",
    "ModoDeBusca",
    "Natureza",
    "NivelDaBarra",
    "Onde",
    "PorCima",
    "Procurou",
    "Quadro",
    "Quebra",
    "Resposta",
    "Selecao",
    "Tamanho",
    "TrocouNumero",
];

#[test]
fn peca_nova_precisa_entrar_no_exame() {
    let (publicas, _) = include_str!("../../src/lib.rs")
        .split_once("pub mod acoes")
        .expect("lib.rs separa as ações das peças");
    let sem_exame: Vec<&str> = publicas
        .lines()
        .skip_while(|linha| !linha.starts_with("pub use"))
        .flat_map(|linha| linha.split(|letra: char| !letra.is_alphanumeric()))
        .filter(|nome| nome.starts_with(char::is_uppercase))
        .filter(|nome| !NAO_SAO_PECAS.contains(nome))
        .filter(|nome| {
            let examinada = |exame: &Exame| {
                exame
                    .peca
                    .split([' ', ','])
                    .any(|examinada| examinada == *nome)
            };
            !EXAMES.iter().any(examinada)
        })
        .collect();
    assert!(sem_exame.is_empty(), "faltam no exame: {sem_exame:?}");
}
