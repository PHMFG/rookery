use std::ops::RangeInclusive;

use gpui::{Bounds, Pixels, Point, Size, point, px, size};

pub(super) const TAMANHO_REAL: f32 = 1.0;
const MAIOR_ZOOM: f32 = 4.0;
const QUASE_NADA: f32 = 1e-4;
const SOBRA_DA_CONTA: Pixels = px(0.01);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PontoDaImagem {
    pub x: f32,
    pub y: f32,
}

impl PontoDaImagem {
    pub(super) const MEIO: Self = Self { x: 0.5, y: 0.5 };

    pub(super) fn dentro(self) -> bool {
        (0.0..=1.0).contains(&self.x) && (0.0..=1.0).contains(&self.y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Zoom {
    Inteira,
    Em(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Vaga {
    pub area: Bounds<Pixels>,
    pub escala: f32,
    pub medida: Size<f32>,
}

impl Vaga {
    pub fn cabe(&self) -> f32 {
        let largura = f32::from(self.area.size.width) * self.escala / self.medida.width;
        let altura = f32::from(self.area.size.height) * self.escala / self.medida.height;
        largura.min(altura).max(f32::EPSILON)
    }

    pub fn faixa(&self) -> RangeInclusive<f32> {
        let cabe = self.cabe();
        cabe.min(TAMANHO_REAL)..=MAIOR_ZOOM.max(cabe)
    }

    pub fn encaixar(&self, zoom: f32) -> Zoom {
        let faixa = self.faixa();
        let zoom = zoom.max(*faixa.start()).min(*faixa.end());
        if (zoom / self.cabe() - 1.0).abs() <= QUASE_NADA {
            Zoom::Inteira
        } else {
            Zoom::Em(zoom)
        }
    }

    pub fn enquadrar(self, zoom: Zoom, centro: PontoDaImagem) -> Enquadre {
        let faixa = self.faixa();
        let zoom = match zoom {
            Zoom::Inteira => self.cabe(),
            Zoom::Em(zoom) => zoom.clamp(*faixa.start(), *faixa.end()),
        };
        let sem_limite = Enquadre {
            vaga: self,
            zoom,
            centro,
        };
        let inteira = sem_limite.inteira();
        let area = self.area.size;
        Enquadre {
            centro: PontoDaImagem {
                x: segurar(centro.x, area.width / inteira.width),
                y: segurar(centro.y, area.height / inteira.height),
            },
            ..sem_limite
        }
    }
}

fn segurar(centro: f32, a_vista: f32) -> f32 {
    if a_vista >= 1.0 {
        0.5
    } else {
        centro.clamp(a_vista / 2.0, 1.0 - a_vista / 2.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Enquadre {
    pub vaga: Vaga,
    pub zoom: f32,
    pub centro: PontoDaImagem,
}

impl Enquadre {
    fn inteira(&self) -> Size<Pixels> {
        let Vaga { escala, medida, .. } = self.vaga;
        size(
            px(medida.width * self.zoom / escala),
            px(medida.height * self.zoom / escala),
        )
    }

    pub fn lugar(&self) -> Bounds<Pixels> {
        let inteira = self.inteira();
        let meio = self.vaga.area.center();
        let na_tela = |lado: Pixels| {
            let escala = self.vaga.escala;
            px((f32::from(lado) * escala).round() / escala)
        };
        let origem = point(
            na_tela(meio.x - inteira.width * self.centro.x),
            na_tela(meio.y - inteira.height * self.centro.y),
        );
        Bounds::new(origem, inteira)
    }

    pub fn maior_lado_a_vista(&self) -> f32 {
        let inteira = self.vaga.enquadrar(Zoom::Inteira, PontoDaImagem::MEIO);
        let lugar = inteira.inteira();
        f32::from(lugar.width.max(lugar.height)) * self.vaga.escala
    }

    pub fn na_tela(&self, ponto: PontoDaImagem) -> Point<Pixels> {
        let lugar = self.lugar();
        lugar.origin + point(lugar.size.width * ponto.x, lugar.size.height * ponto.y)
    }

    pub fn na_imagem(&self, ponto: Point<Pixels>) -> PontoDaImagem {
        let lugar = self.lugar();
        PontoDaImagem {
            x: (ponto.x - lugar.left()) / lugar.size.width,
            y: (ponto.y - lugar.top()) / lugar.size.height,
        }
    }

    pub fn aproximar(&self, zoom: f32, fixo: Point<Pixels>) -> (Zoom, PontoDaImagem) {
        let parado = self.na_imagem(fixo);
        let zoom = self.vaga.encaixar(zoom);
        let novo = Self {
            zoom: match zoom {
                Zoom::Inteira => self.vaga.cabe(),
                Zoom::Em(zoom) => zoom,
            },
            ..*self
        };
        let (inteira, meio) = (novo.inteira(), self.vaga.area.center());
        let centro = PontoDaImagem {
            x: parado.x + (meio.x - fixo.x) / inteira.width,
            y: parado.y + (meio.y - fixo.y) / inteira.height,
        };
        (zoom, self.vaga.enquadrar(zoom, centro).centro)
    }

    pub fn mover(&self, passo: Point<Pixels>) -> PontoDaImagem {
        let inteira = self.inteira();
        let centro = PontoDaImagem {
            x: self.centro.x - passo.x / inteira.width,
            y: self.centro.y - passo.y / inteira.height,
        };
        self.vaga.enquadrar(Zoom::Em(self.zoom), centro).centro
    }

    pub fn passa_da_area(&self) -> (bool, bool) {
        let (inteira, area) = (self.inteira(), self.vaga.area.size);
        let passa = |inteira: Pixels, area: Pixels| inteira > area + SOBRA_DA_CONTA;
        (
            passa(inteira.width, area.width),
            passa(inteira.height, area.height),
        )
    }
}

pub(super) fn degrau(zoom: f32, passo: f32) -> f32 {
    let novo = zoom * passo;
    let cruzou = (zoom < TAMANHO_REAL) != (novo < TAMANHO_REAL) && zoom != TAMANHO_REAL;
    if cruzou { TAMANHO_REAL } else { novo }
}

pub(super) fn fracao(zoom: f32, faixa: &RangeInclusive<f32>) -> f32 {
    let largura = (faixa.end() / faixa.start()).ln();
    if largura > 0.0 {
        ((zoom / faixa.start()).ln() / largura).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub(super) fn da_fracao(fracao: f32, faixa: &RangeInclusive<f32>) -> f32 {
    faixa.start() * (faixa.end() / faixa.start()).powf(fracao)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn vaga(largura: f32, altura: f32) -> Vaga {
        Vaga {
            area: Bounds::new(point(px(100.0), px(50.0)), size(px(800.0), px(600.0))),
            escala: 2.0,
            medida: size(largura, altura),
        }
    }

    fn perto(um: Point<Pixels>, outro: Point<Pixels>) -> bool {
        let desvio = um - outro;
        desvio.x.abs() <= px(0.51) && desvio.y.abs() <= px(0.51)
    }

    #[test]
    fn a_imagem_inteira_cabe_e_fica_no_meio() {
        let enquadre =
            vaga(6000.0, 4000.0).enquadrar(Zoom::Inteira, PontoDaImagem { x: 0.0, y: 1.0 });
        let lugar = enquadre.lugar();
        assert!((lugar.size.width - px(800.0)).abs() < px(0.01));
        assert!(perto(lugar.center(), enquadre.vaga.area.center()));
    }

    #[test]
    fn a_imagem_inteira_nunca_passa_da_area_por_conta_do_arredondamento() {
        for (largura, altura) in [(6000.0, 4000.0), (3001.0, 1999.0), (37.0, 911.0)] {
            for folga in 0..40 {
                let mut vaga = vaga(largura, altura);
                vaga.area.size.width += px(folga as f32 * 7.3);
                let enquadre = vaga.enquadrar(Zoom::Inteira, PontoDaImagem::MEIO);
                assert_eq!(enquadre.passa_da_area(), (false, false));
            }
        }
    }

    #[test]
    fn no_tamanho_real_cada_ponto_da_imagem_e_um_ponto_da_tela() {
        for x in [0.31, 0.5, 0.777] {
            let centro = PontoDaImagem { x, y: 0.4 };
            let lugar = vaga(6001.0, 4003.0)
                .enquadrar(Zoom::Em(1.0), centro)
                .lugar();
            assert_eq!(lugar.size, size(px(3000.5), px(2001.5)));
            for canto in [lugar.left(), lugar.top()] {
                assert_eq!((f32::from(canto) * 2.0).fract(), 0.0);
            }
        }
    }

    #[test]
    fn o_ponto_debaixo_do_mouse_fica_parado_ao_aproximar() {
        let vaga = vaga(6000.0, 4000.0);
        let antes = vaga.enquadrar(Zoom::Em(0.5), PontoDaImagem { x: 0.4, y: 0.6 });
        let mouse = point(px(320.0), px(410.0));
        let marcado = antes.na_imagem(mouse);
        for zoom in [0.6, 1.0, 2.5, 4.0] {
            let (zoom, centro) = antes.aproximar(zoom, mouse);
            let depois = vaga.enquadrar(zoom, centro);
            assert!(perto(depois.na_tela(marcado), mouse), "{zoom:?}");
        }
    }

    #[test]
    fn a_imagem_nunca_descola_da_borda() {
        let vaga = vaga(6000.0, 4000.0);
        let mut enquadre = vaga.enquadrar(Zoom::Em(1.0), PontoDaImagem::MEIO);
        for passo in [5000.0, -9000.0] {
            enquadre.centro = enquadre.mover(point(px(passo), px(passo)));
            let (lugar, area) = (enquadre.lugar(), vaga.area);
            assert!(lugar.left() <= area.left() && lugar.top() <= area.top());
            assert!(lugar.right() >= area.right() - px(0.5));
            assert!(lugar.bottom() >= area.bottom() - px(0.5));
        }
    }

    #[test]
    fn ida_e_volta_entre_a_tela_e_a_imagem() {
        let enquadre =
            vaga(300.0, 9000.0).enquadrar(Zoom::Em(3.0), PontoDaImagem { x: 0.5, y: 0.2 });
        let ponto = PontoDaImagem { x: 0.25, y: 0.21 };
        let volta = enquadre.na_imagem(enquadre.na_tela(ponto));
        assert!((volta.x - ponto.x).abs() < 1e-4 && (volta.y - ponto.y).abs() < 1e-4);
    }

    #[test]
    fn imagem_pequena_cresce_ate_caber_e_volta_ao_tamanho_real() {
        let vaga = vaga(16.0, 16.0);
        assert_eq!(vaga.faixa(), 1.0..=75.0);
        assert_eq!(vaga.encaixar(80.0), Zoom::Inteira);
        assert_eq!(vaga.encaixar(9.0), Zoom::Em(9.0));
        assert_eq!(vaga.encaixar(0.1), Zoom::Em(1.0));
    }

    #[test]
    fn o_passo_do_zoom_para_no_tamanho_real() {
        assert_eq!(degrau(0.9, 1.25), 1.0);
        assert_eq!(degrau(1.0, 1.25), 1.25);
        assert_eq!(degrau(1.1, 0.8), 1.0);
        assert_eq!(degrau(1.0, 0.8), 0.8);
    }

    #[test]
    fn o_deslizante_vai_de_ponta_a_ponta() {
        let faixa = 0.2..=4.0;
        assert_eq!(fracao(0.2, &faixa), 0.0);
        assert_eq!(fracao(4.0, &faixa), 1.0);
        for zoom in [0.3, 1.0, 3.0] {
            let volta = da_fracao(fracao(zoom, &faixa), &faixa);
            assert!((volta - zoom).abs() < 1e-3);
        }
        assert_eq!(fracao(75.0, &(75.0..=75.0)), 0.0);
    }
}
