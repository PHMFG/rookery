use gpui::{AppContext, Context, Entity, IntoElement, Render, Window};
use rookery_ui::{AreaDeTexto, Busca, Campo, CampoNumerico, Seletor};

use super::{MOTIVO, com_largura, grupo, linha};

pub(super) struct Escrita {
    campo: Entity<Campo>,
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
