use gpui::{AnyElement, AppContext, Context, Entity, IntoElement, Render, SharedString, Window};
use rookery_ui::{
    AreaDeTexto, Botao, BotaoDeIcone, Busca, Campo, CampoNumerico, Chave, Deslizante, Destaque,
    Estado, Icone, Interruptor, LinhaDeAjuste, MarcaDeSelecao, Marcacao, Medidor, Segmentado,
    Seletor, Tamanho,
};

use super::{com_largura, grupo, linha};

const MOTIVO: &str = "Escolha um item antes";

pub(super) struct Controles {
    campo: Entity<Campo>,
    com_erro: Entity<Campo>,
    parado: Entity<Campo>,
    numero: Entity<CampoNumerico>,
    busca: Entity<Busca>,
    seletor: Entity<Seletor>,
    seletor_parado: Entity<Seletor>,
    notas: Entity<AreaDeTexto>,
    vista: usize,
    tamanho: f32,
    nota: u8,
    chave: Chave,
    marcacao: Marcacao,
    favorito: Estado,
}

impl Controles {
    pub fn novos(janela: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            campo: cx.new(|cx| Campo::novo("Nome", cx).exemplo("Nome da pasta", cx)),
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
                .ao_clicar(cx.listener(|controles, _, _, cx| {
                    controles.favorito = Estado::from(controles.favorito == Estado::Comum);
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
                .ao_trocar(cx.processor(|controles, nova: Chave, janela, cx| {
                    controles.trocar_chave(nova.outra(), janela, cx);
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
                .ao_marcar(cx.processor(|controles, nova, _, cx| {
                    controles.marcacao = nova;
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
        .ao_mudar(cx.processor(|controles, novo, _, cx| {
            controles.tamanho = novo;
            cx.notify();
        }))
    }

    fn medidores(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![
            Medidor::novo("nota", "Nota", self.nota)
                .ao_mudar(cx.processor(|controles, nova, _, cx| {
                    controles.nota = nova;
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
            .ao_escolher(cx.processor(|controles, nova, _, cx| {
                controles.vista = nova;
                cx.notify();
            }))
            .into_any_element()
    }
}

impl Render for Controles {
    fn render(&mut self, _janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ajuste = LinhaDeAjuste::nova("ajuste", "Som ao importar", self.chave)
            .ajuda("Toca quando termina.")
            .ao_trocar(cx.processor(Self::trocar_chave));
        grupo(vec![
            linha("Botão", Self::botoes()),
            linha("Botão de ícone", self.botoes_de_icone(cx)),
            linha(
                "Campo",
                vec![
                    com_largura(self.campo.clone()),
                    com_largura(self.com_erro.clone()),
                    com_largura(self.parado.clone()),
                ],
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
            linha("Segmentado", vec![self.segmentado(cx)]),
            linha("Deslizante", vec![com_largura(self.deslizante(cx))]),
            linha("Medidor", self.medidores(cx)),
            linha("Interruptor", self.chaves(cx)),
            linha("Marca de seleção", self.marcas(cx)),
            linha("Linha de ajuste", vec![com_largura(ajuste)]),
        ])
    }
}
