use gpui::{
    AnyElement, App, AppContext, Context, Entity, Focusable, IntoElement, ParentElement, Render,
    Window, div,
};
use rookery_tokens::texto;
use rookery_ui::{
    Aviso, Avisos, Botao, Campo, ComMenu, Dialogo, Dica, Entrada, Estado, Icone, ItemDeMenu, Menu,
    Natureza, SuperficieFlutuante, Texto,
};

use super::{grupo, linha};

pub(super) struct Flutuantes {
    menu: Entity<Menu>,
    dica: Entity<Dica>,
    criar: Entity<Dialogo>,
    apagar: Entity<Dialogo>,
    avisos: Entity<Avisos>,
}

impl Flutuantes {
    pub fn novos(avisos: Entity<Avisos>, cx: &mut Context<Self>) -> Self {
        let nome = cx.new(|cx| Campo::novo("Nome da pasta", cx).exemplo("Nome da pasta", cx));
        let primeiro = nome.focus_handle(cx);
        Self {
            menu: cx.new(|cx| Menu::novo("Ações", entradas(), cx)),
            dica: cx.new(|_| Dica::nova("Buscar").atalho("⌘F")),
            criar: cx.new(|cx| {
                Dialogo::novo(
                    "Criar uma pasta?",
                    "Ela aparece na barra lateral.",
                    "Criar",
                    cx,
                )
                .conteudo(nome, Some(primeiro))
            }),
            apagar: cx.new(|cx| {
                Dialogo::novo(
                    "Apagar 3 itens para sempre?",
                    "Não dá para desfazer.",
                    "Apagar",
                    cx,
                )
                .natureza(Natureza::Apagar)
            }),
            avisos,
        }
    }

    fn dialogos(&self) -> Vec<AnyElement> {
        let abrir = |id: &'static str, rotulo: &'static str, dialogo: &Entity<Dialogo>| {
            let aberto = dialogo.clone();
            div()
                .child(Botao::novo(id, rotulo).ao_clicar(move |_, janela, cx| {
                    aberto.update(cx, |dialogo, cx| dialogo.abrir(janela, cx));
                }))
                .child(dialogo.clone())
                .into_any_element()
        };
        vec![
            abrir("criar", "Com campo", &self.criar),
            abrir("apagar", "Que apaga", &self.apagar),
        ]
    }

    fn botoes_de_aviso(&self) -> Vec<AnyElement> {
        let mostrar = |id: &'static str, rotulo: &'static str, aviso: Aviso| {
            let avisos = self.avisos.clone();
            Botao::novo(id, rotulo)
                .ao_clicar(move |_, janela, cx| {
                    avisos.update(cx, |avisos, cx| avisos.mostrar(aviso.clone(), janela, cx));
                })
                .into_any_element()
        };
        vec![
            mostrar(
                "desfazer",
                "Com desfazer",
                Aviso::novo("3 itens na lixeira.").oferecer("Desfazer", |_, _| {}),
            ),
            mostrar(
                "andamento",
                "Em andamento",
                Aviso::andamento("Importando 120 de 300.", 0.4),
            ),
            mostrar(
                "erro",
                "De erro",
                Aviso::erro("O disco está cheio. Libere espaço e tente de novo."),
            ),
        ]
    }
}

fn entradas() -> Vec<Entrada> {
    let agir = |_: &mut Window, _: &mut App| {};
    vec![
        ItemDeMenu::novo("Abrir")
            .atalho("↩")
            .ao_escolher(agir)
            .into(),
        ItemDeMenu::novo("Favorito")
            .marcado(Estado::Ativo)
            .ao_escolher(agir)
            .into(),
        ItemDeMenu::novo("Mover para")
            .icone(Icone::Pasta)
            .submenu([
                Entrada::Grupo("Recentes".into()),
                ItemDeMenu::novo("Viagens").ao_escolher(agir).into(),
                ItemDeMenu::novo("Pantanal").ao_escolher(agir).into(),
            ])
            .into(),
        ItemDeMenu::novo("Exportar")
            .icone(Icone::Exportar)
            .desativado("O arquivo ainda está chegando")
            .into(),
        Entrada::Divisor,
        ItemDeMenu::novo("Apagar")
            .icone(Icone::Lixeira)
            .atalho("⌫")
            .natureza(Natureza::Apagar)
            .ao_escolher(agir)
            .into(),
    ]
}

impl Render for Flutuantes {
    fn render(&mut self, _janela: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let gatilho = Botao::novo("menu", "Abrir menu").ao_clicar(Menu::alternador(&self.menu));
        grupo(vec![
            linha(
                "Menu",
                vec![ComMenu::novo(gatilho, &self.menu).into_any_element()],
            ),
            linha("Dica", vec![self.dica.clone().into_any_element()]),
            linha(
                "Superfície flutuante",
                vec![
                    SuperficieFlutuante::nova()
                        .child(Texto::novo("Qualquer conteúdo", texto::CORPO_MEDIO))
                        .into_any_element(),
                ],
            ),
            linha("Diálogo", self.dialogos()),
            linha("Aviso", self.botoes_de_aviso()),
        ])
    }
}
