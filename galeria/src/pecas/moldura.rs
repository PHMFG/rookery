use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div};
use rookery_ui::{
    BotaoDeIcone, Busca, Estado, Icone, ItemDeNavegacao, Moldura, Onde, Placa, PorCima,
    Propriedade, Quebra, TituloDeGrupo, Vazio,
};

pub(crate) struct Exemplo {
    busca: Entity<Busca>,
    por_cima: PorCima,
}

impl Exemplo {
    pub fn novo(cx: &mut Context<Self>) -> Self {
        Self {
            busca: cx.new(|cx| Busca::nova("Buscar", cx)),
            por_cima: PorCima::Nada,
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
        if quebra < Quebra::Media {
            moldura = moldura.ferramenta(
                BotaoDeIcone::novo("barra", Icone::Barra, "Barra lateral").ao_clicar(
                    cx.listener(|exemplo, _, _, cx| exemplo.mostrar(PorCima::Barra, cx)),
                ),
            );
        }
        moldura = moldura.ferramenta(self.busca.clone());
        if quebra < Quebra::Larga {
            moldura = moldura.ferramenta(
                BotaoDeIcone::novo("detalhes", Icone::Info, "Detalhes").ao_clicar(
                    cx.listener(|exemplo, _, _, cx| exemplo.mostrar(PorCima::Inspetor, cx)),
                ),
            );
        }
        moldura
    }
}
