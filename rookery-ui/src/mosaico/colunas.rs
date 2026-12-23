use gpui::{
    AnyElement, App, Context, Div, Entity, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, SharedString, Styled, Text, canvas, div, px,
};
use rookery_tokens::{espaco, texto, traco};

use super::Mosaico;
use super::arranjo::{RECUO_DO_NOME, Vista};
use crate::aparencia::{ComTema, com_estilo, tinta};
use crate::medida;

const NOME: &str = "Nome";
pub(super) const VAO: f32 = espaco::E16;

#[derive(Clone, Debug, PartialEq)]
pub struct ColunaDaLista {
    nome: SharedString,
    largura: f32,
    numero: bool,
}

impl ColunaDaLista {
    pub fn nova(nome: impl Into<SharedString>, largura: f32) -> Self {
        Self {
            nome: nome.into(),
            largura: largura.max(1.0),
            numero: false,
        }
    }

    pub fn numero(mut self) -> Self {
        self.numero = true;
        self
    }

    fn celula(&self, dizer: SharedString) -> Div {
        let celula = div()
            .flex_none()
            .w(px(self.largura))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .child(Text::new_inaccessible(dizer));
        if self.numero {
            celula.text_right()
        } else {
            celula
        }
    }
}

fn quantas_cabem(colunas: &[ColunaDaLista], largura: f32) -> usize {
    let sobra = largura - RECUO_DO_NOME - espaco::E8 - medida::NOME_NA_LISTA;
    colunas
        .iter()
        .scan(0.0, |ocupado, coluna| {
            *ocupado += VAO + coluna.largura;
            Some(*ocupado)
        })
        .take_while(|ocupado| *ocupado <= sobra)
        .count()
}

impl Mosaico {
    pub fn mostrar_colunas(
        &mut self,
        colunas: impl IntoIterator<Item = ColunaDaLista>,
        cx: &mut Context<Self>,
    ) {
        let colunas: Vec<_> = colunas.into_iter().collect();
        if colunas != self.colunas {
            self.colunas = colunas;
            cx.notify();
        }
    }

    pub(super) fn em_colunas(&self) -> bool {
        self.vista == Vista::Lista && !self.colunas.is_empty()
    }

    pub(super) fn colunas_a_vista(&self, largura: Pixels) -> &[ColunaDaLista] {
        if self.em_colunas() {
            &self.colunas[..quantas_cabem(&self.colunas, f32::from(largura))]
        } else {
            &[]
        }
    }

    pub(super) fn dados(
        &self,
        indice: usize,
        largura: Pixels,
        com_leitor: bool,
    ) -> Vec<SharedString> {
        let quantos = if com_leitor && self.em_colunas() {
            self.colunas.len()
        } else {
            self.colunas_a_vista(largura).len()
        };
        (0..quantos)
            .map(|qual| self.acervo.dado(indice, qual).into())
            .collect()
    }

    pub(super) fn celulas(
        &self,
        dados: &[SharedString],
        largura: Pixels,
        cx: &App,
    ) -> Vec<AnyElement> {
        let cor = cx.tema().texto.medio;
        self.colunas_a_vista(largura)
            .iter()
            .zip(dados)
            .map(|(coluna, dado)| {
                coluna
                    .celula(dado.clone())
                    .text_color(tinta(cor))
                    .into_any_element()
            })
            .collect()
    }

    pub(super) fn dados_ditos(&self, dados: &[SharedString]) -> Option<String> {
        let ditos: Vec<_> = self
            .colunas
            .iter()
            .zip(dados)
            .filter(|(_, dado)| !dado.is_empty())
            .map(|(coluna, dado)| format!("{}: {dado}", coluna.nome))
            .collect();
        (!ditos.is_empty()).then(|| ditos.join(", "))
    }

    fn titulos(&self, largura: Pixels, cx: &App) -> Div {
        let tema = cx.tema();
        let titulos = self
            .colunas_a_vista(largura)
            .iter()
            .map(|coluna| coluna.celula(coluna.nome.clone()));
        com_estilo(div(), texto::ROTULO_PEQUENO)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(VAO))
            .size_full()
            .pl(px(RECUO_DO_NOME))
            .pr(px(espaco::E8))
            .border_b(px(traco::FINO))
            .border_color(tinta(tema.borda.sutil))
            .text_color(tinta(tema.texto.fraco))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Text::new_inaccessible(NOME.into())),
            )
            .children(titulos)
    }
}

pub(super) fn cabecalho(mosaico: Entity<Mosaico>) -> impl IntoElement {
    canvas(
        move |area, janela, cx| {
            let titulos = mosaico.read(cx).titulos(area.size.width, cx);
            let mut titulos = titulos.into_any_element();
            titulos.prepaint_as_root(area.origin, area.size.map(Into::into), janela, cx);
            titulos
        },
        |_, mut titulos, janela, cx| titulos.paint(janela, cx),
    )
    .flex_none()
    .h(px(medida::CABECALHO_DA_LISTA))
    .mx(px(espaco::E12))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn sem_largura_as_ultimas_colunas_saem_primeiro() {
        let colunas = [
            ColunaDaLista::nova("Formato", 60.0),
            ColunaDaLista::nova("Medidas", 100.0),
            ColunaDaLista::nova("Tamanho", 80.0).numero(),
        ];
        let fixo = RECUO_DO_NOME + espaco::E8 + medida::NOME_NA_LISTA;
        let todas = fixo + 3.0 * VAO + 240.0;
        assert_eq!(quantas_cabem(&colunas, todas), 3);
        assert_eq!(quantas_cabem(&colunas, todas - 1.0), 2);
        assert_eq!(quantas_cabem(&colunas, fixo + VAO + 60.0), 1);
        assert_eq!(quantas_cabem(&colunas, fixo), 0);
        assert_eq!(quantas_cabem(&colunas, 0.0), 0);
    }
}
