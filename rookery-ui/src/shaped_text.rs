use std::ops::Range;
use std::rc::Rc;

use gpui::{
    App, Bounds, Font, Pixels, Point, SharedString, Size, TextAlign, TextRun, Window, WrappedLine,
    point, px, size,
};

struct Paragrafo {
    inicio: usize,
    topo: Pixels,
    texto: WrappedLine,
}

#[derive(Clone)]
pub(crate) struct Letra {
    pub fonte: Font,
    pub tamanho: Pixels,
    pub linha: Pixels,
}

impl Letra {
    pub fn atual(janela: &Window) -> Self {
        let estilo = janela.text_style();
        Self {
            fonte: estilo.font(),
            tamanho: estilo.font_size.to_pixels(janela.rem_size()),
            linha: janela.line_height(),
        }
    }
}

#[derive(Clone)]
pub(crate) struct Moldado {
    paragrafos: Rc<[Paragrafo]>,
    linha: Pixels,
}

impl Moldado {
    pub fn novo(
        texto: SharedString,
        trechos: &[TextRun],
        largura: Option<Pixels>,
        letra: &Letra,
        janela: &Window,
    ) -> Self {
        let linha = letra.linha;
        let formadas = janela
            .text_system()
            .shape_text(texto, letra.tamanho, trechos, largura, None)
            .unwrap_or_default();
        let (mut inicio, mut topo) = (0, Pixels::ZERO);
        let paragrafos = formadas
            .into_iter()
            .map(|texto| {
                let paragrafo = Paragrafo {
                    inicio,
                    topo,
                    texto,
                };
                inicio += paragrafo.texto.len() + '\n'.len_utf8();
                topo += paragrafo.altura(linha);
                paragrafo
            })
            .collect();
        Self { paragrafos, linha }
    }

    pub fn tamanho(&self) -> Size<Pixels> {
        let largura = self
            .paragrafos
            .iter()
            .fold(Pixels::ZERO, |maior, p| maior.max(p.texto.width()));
        let altura = self
            .paragrafos
            .last()
            .map_or(self.linha, |ultimo| ultimo.topo + ultimo.altura(self.linha));
        size(largura, altura)
    }

    fn do_indice(&self, indice: usize) -> Option<&Paragrafo> {
        let depois = self
            .paragrafos
            .partition_point(|paragrafo| paragrafo.inicio <= indice);
        self.paragrafos.get(depois.checked_sub(1)?)
    }

    pub fn lugar_de(&self, indice: usize) -> Point<Pixels> {
        let Some(paragrafo) = self.do_indice(indice) else {
            return Point::default();
        };
        let dentro = (indice - paragrafo.inicio).min(paragrafo.texto.len());
        let lugar = paragrafo
            .texto
            .position_for_index(dentro, self.linha)
            .unwrap_or_default();
        lugar + point(Pixels::ZERO, paragrafo.topo)
    }

    pub fn indice_em(&self, ponto: Point<Pixels>) -> usize {
        let y = ponto.y.max(Pixels::ZERO);
        let depois = self
            .paragrafos
            .partition_point(|paragrafo| paragrafo.topo <= y);
        let Some(paragrafo) = depois
            .checked_sub(1)
            .and_then(|indice| self.paragrafos.get(indice))
        else {
            return 0;
        };
        let ultima = paragrafo.altura(self.linha) - px(1.0);
        let dentro = point(ponto.x, (y - paragrafo.topo).min(ultima));
        let achado = paragrafo
            .texto
            .closest_index_for_position(dentro, self.linha)
            .unwrap_or_else(|perto| perto);
        paragrafo.inicio + achado
    }

    pub fn na_mesma_linha(&self, indice: usize) -> Range<usize> {
        let y = self.lugar_de(indice).y;
        self.indice_em(point(Pixels::ZERO, y))..self.indice_em(point(Pixels::MAX, y))
    }

    pub fn faixas(&self, escolhida: &Range<usize>, largura: Pixels) -> Vec<Bounds<Pixels>> {
        let (inicio, fim) = (self.lugar_de(escolhida.start), self.lugar_de(escolhida.end));
        let altura = |topo: Pixels, ate: Pixels| size(Pixels::ZERO, ate - topo).height;
        if inicio.y == fim.y {
            return vec![Bounds::new(inicio, size(fim.x - inicio.x, self.linha))];
        }
        let segunda = inicio.y + self.linha;
        let mut faixas = vec![Bounds::new(inicio, size(largura - inicio.x, self.linha))];
        if fim.y > segunda {
            faixas.push(Bounds::new(
                point(Pixels::ZERO, segunda),
                size(largura, altura(segunda, fim.y)),
            ));
        }
        faixas.push(Bounds::new(
            point(Pixels::ZERO, fim.y),
            size(fim.x, self.linha),
        ));
        faixas
    }

    pub fn linha(&self) -> Pixels {
        self.linha
    }

    pub fn pintar(&self, origem: Point<Pixels>, janela: &mut Window, cx: &mut App) {
        for paragrafo in self.paragrafos.iter() {
            let _letra_sem_desenho = paragrafo.texto.paint(
                origem + point(Pixels::ZERO, paragrafo.topo),
                self.linha,
                TextAlign::Left,
                None,
                janela,
                cx,
            );
        }
    }
}

impl Paragrafo {
    fn altura(&self, linha: Pixels) -> Pixels {
        self.texto.size(linha).height
    }
}
