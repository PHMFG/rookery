use gpui::{AnyElement, Context, IntoElement, Render, SharedString, Window};
use rookery_ui::{
    Botao, BotaoDeIcone, Chave, Deslizante, Destaque, Estado, Icone, Interruptor, LinhaDeAjuste,
    MarcaDeSelecao, Marcacao, Medidor, Segmentado, Tamanho,
};

use super::{MOTIVO, com_largura, grupo, linha};

pub(super) struct Escolhas {
    vista: usize,
    tamanho: f32,
    nota: u8,
    chave: Chave,
    marcacao: Marcacao,
    favorito: Estado,
}

impl Escolhas {
    pub fn novas() -> Self {
        Self {
            vista: 0,
            tamanho: 180.0,
            nota: 3,
            chave: Chave::Ligada,
            marcacao: Marcacao::Parcial,
            favorito: Estado::Ativo,
        }
    }

    fn botoes() -> Vec<AnyElement> {
        let destaques = [
            ("primario", "Importar", Destaque::Primario),
            ("secundario", "Exportar", Destaque::Secundario),
            ("fantasma", "Cancelar", Destaque::Fantasma),
        ];
        let mut botoes: Vec<AnyElement> = destaques
            .into_iter()
            .map(|(id, rotulo, destaque)| Botao::novo(id, rotulo).destaque(destaque))
            .map(IntoElement::into_any_element)
            .collect();
        botoes.push(
            Botao::novo("grande", "Nova pasta")
                .destaque(Destaque::Primario)
                .tamanho(Tamanho::Grande)
                .icone(Icone::Mais)
                .into_any_element(),
        );
        botoes.push(
            Botao::novo("parado", "Apagar")
                .icone(Icone::Lixeira)
                .desativado(MOTIVO)
                .into_any_element(),
        );
        botoes
    }

    fn botoes_de_icone(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let favorito = self.favorito;
        vec![
            BotaoDeIcone::novo("ajustes", Icone::Ajustes, "Ajustes")
                .atalho("⌘,")
                .into_any_element(),
            BotaoDeIcone::novo("favorito", Icone::Estrela, "Favorito")
                .estado(favorito)
                .ao_clicar(cx.listener(|escolhas, _, _, cx| {
                    escolhas.favorito = Estado::from(escolhas.favorito == Estado::Comum);
                    cx.notify();
                }))
                .into_any_element(),
            BotaoDeIcone::novo("lixeira", Icone::Lixeira, "Apagar")
                .desativado(MOTIVO)
                .into_any_element(),
        ]
    }

    fn chaves(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![
            Interruptor::novo("interruptor", "Som", self.chave)
                .ao_trocar(cx.processor(Self::trocar_chave))
                .into_any_element(),
            Interruptor::novo("outro", "Avisos", self.chave.outra())
                .ao_trocar(cx.processor(|escolhas, nova: Chave, janela, cx| {
                    escolhas.trocar_chave(nova.outra(), janela, cx);
                }))
                .into_any_element(),
            Interruptor::novo("parado", "Rede", Chave::Desligada)
                .desativado(MOTIVO)
                .into_any_element(),
        ]
    }

    fn trocar_chave(&mut self, nova: Chave, _janela: &mut Window, cx: &mut Context<Self>) {
        self.chave = nova;
        cx.notify();
    }

    fn marcas(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut marcas: Vec<AnyElement> = [Marcacao::Vazia, Marcacao::Parcial, Marcacao::Marcada]
            .into_iter()
            .enumerate()
            .map(|(indice, marcacao)| {
                let nome = SharedString::from(format!("{marcacao:?}"));
                MarcaDeSelecao::nova(("marca", indice), nome, marcacao).into_any_element()
            })
            .collect();
        marcas.push(
            MarcaDeSelecao::nova("viva", "Clique para mudar", self.marcacao)
                .ao_marcar(cx.processor(|escolhas, nova, _, cx| {
                    escolhas.marcacao = nova;
                    cx.notify();
                }))
                .into_any_element(),
        );
        marcas
    }

    fn deslizante(&self, cx: &mut Context<Self>) -> Deslizante {
        Deslizante::novo(
            "tamanho",
            "Tamanho das miniaturas",
            self.tamanho,
            120.0..=320.0,
        )
        .passo(10.0)
        .dizer(|pontos| format!("{pontos:.0} pontos"))
        .ao_mudar(cx.processor(|escolhas, novo, _, cx| {
            escolhas.tamanho = novo;
            cx.notify();
        }))
    }

    fn medidores(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![
            Medidor::novo("nota", "Nota", self.nota)
                .ao_mudar(cx.processor(|escolhas, nova, _, cx| {
                    escolhas.nota = nova;
                    cx.notify();
                }))
                .into_any_element(),
            Medidor::novo("semelhanca", "Semelhança", 4).into_any_element(),
        ]
    }

    fn segmentado(&self, cx: &mut Context<Self>) -> AnyElement {
        Segmentado::novo("vista", "Vista", self.vista)
            .opcao_com_icone(Icone::Mosaico, "Mosaico")
            .opcao_com_icone(Icone::Grade, "Grade")
            .opcao_com_icone(Icone::Lista, "Lista")
            .ao_escolher(cx.processor(|escolhas, nova, _, cx| {
                escolhas.vista = nova;
                cx.notify();
            }))
            .into_any_element()
    }
}

impl Render for Escolhas {
    fn render(&mut self, _janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ajuste = LinhaDeAjuste::nova("ajuste", "Som ao importar", self.chave)
            .ajuda("Toca quando termina.")
            .ao_trocar(cx.processor(Self::trocar_chave));
        grupo(vec![
            linha("Botão", Self::botoes()),
            linha("Botão de ícone", self.botoes_de_icone(cx)),
            linha("Segmentado", vec![self.segmentado(cx)]),
            linha("Deslizante", vec![com_largura(self.deslizante(cx))]),
            linha("Medidor", self.medidores(cx)),
            linha("Interruptor", self.chaves(cx)),
            linha("Marca de seleção", self.marcas(cx)),
            linha("Linha de ajuste", vec![com_largura(ajuste)]),
        ])
    }
}
