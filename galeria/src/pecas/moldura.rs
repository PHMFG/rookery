use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div};
use rookery_ui::{
    BotaoDeIcone, Busca, Coluna, Estado, Icone, ItemDeNavegacao, Moldura, Onde, Placa, PorCima,
    Propriedade, Quebra, TituloDeGrupo, Vazio,
};

pub(crate) struct Exemplo {
    busca: Entity<Busca>,
    por_cima: PorCima,
    lateral: Coluna,
    detalhes: Coluna,
}

impl Exemplo {
    pub fn novo(cx: &mut Context<Self>) -> Self {
        Self {
            busca: cx.new(|cx| Busca::nova("Buscar", cx)),
            por_cima: PorCima::Nada,
            lateral: Coluna::Aberta,
            detalhes: Coluna::Aberta,
        }
    }

    fn mostrar(&mut self, coluna: PorCima, cx: &mut Context<Self>) {
        self.por_cima = if self.por_cima == coluna {
            PorCima::Nada
        } else {
            coluna
        };
        cx.notify();
    }
}

impl Render for Exemplo {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let exemplo = cx.entity();
        let quebra = Quebra::da_largura(janela.viewport_size().width);
        let placa = Placa::nova("galeria")
            .acao(BotaoDeIcone::novo("nova", Icone::Mais, "Novo").onde(Onde::Placa));
        let conteudo = div().size_full().flex().justify_center().child(Vazio::novo(
            Icone::Mosaico,
            "Aqui vai o conteúdo",
            "A moldura muda sozinha com a largura da janela.",
        ));
        let mut moldura = Moldura::nova(placa, conteudo)
            .por_cima(self.por_cima)
            .coluna_lateral(self.lateral)
            .coluna_do_inspetor(self.detalhes)
            .na_barra(TituloDeGrupo::novo("Biblioteca").onde(Onde::Chassi))
            .na_barra(
                ItemDeNavegacao::novo("tudo", Icone::Biblioteca, "Tudo")
                    .contagem("300")
                    .estado(Estado::Ativo),
            )
            .na_barra(ItemDeNavegacao::novo("entrada", Icone::Entrada, "Entrada").contagem("8"))
            .inspetor(Propriedade::nova("formato", "Formato", "PNG"))
            .ao_recolher(move |_, cx| {
                exemplo.update(cx, |exemplo, cx| exemplo.mostrar(PorCima::Nada, cx));
            });
        moldura = moldura.ferramenta(
            BotaoDeIcone::novo("barra", Icone::Barra, "Barra lateral").ao_clicar(cx.listener(
                move |exemplo, _, _, cx| {
                    if quebra < Quebra::Media {
                        exemplo.mostrar(PorCima::Barra, cx);
                    } else {
                        exemplo.lateral = exemplo.lateral.outra();
                        cx.notify();
                    }
                },
            )),
        );
        moldura = moldura.ferramenta(self.busca.clone());
        moldura.ferramenta(
            BotaoDeIcone::novo("detalhes", Icone::Info, "Detalhes").ao_clicar(cx.listener(
                move |exemplo, _, _, cx| {
                    if quebra < Quebra::Larga {
                        exemplo.mostrar(PorCima::Inspetor, cx);
                    } else {
                        exemplo.detalhes = exemplo.detalhes.outra();
                        cx.notify();
                    }
                },
            )),
        )
    }
}
