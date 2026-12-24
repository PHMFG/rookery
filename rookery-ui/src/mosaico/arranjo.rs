use gpui::{Bounds, Pixels, point, px, size};
use rookery_tokens::{altura, espaco, raio};

use super::Acervo;
use crate::disposicao::{Disposicao, Lugar};
use crate::medida;
use crate::movimento::curva::entre;

pub(super) const MARGEM: f64 = espaco::E12 as f64;
const LINHA: f32 = altura::CONTROLE_GRANDE;
const FOTO_NA_LINHA: (f32, f32) = (40.0, 28.0);
pub(super) const RECUO_DO_NOME: f32 = FOTO_NA_LINHA.0 + espaco::E4 + espaco::E8;
const QUADRADO: f32 = 1.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Vista {
    #[default]
    Mosaico,
    Grade,
    Lista,
}

impl Vista {
    fn altura_por_largura(self, acervo: &dyn Acervo, indice: usize) -> f32 {
        match self {
            Self::Grade => QUADRADO,
            Self::Mosaico | Self::Lista => {
                let quadro = acervo.quadro(indice);
                quadro.altura / quadro.largura
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Legenda {
    #[default]
    Oculta,
    Visivel,
}

impl Legenda {
    fn altura(self) -> f32 {
        match self {
            Self::Oculta => 0.0,
            Self::Visivel => espaco::E4 + medida::ALTURA_DA_LEGENDA,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Posto {
    pub foto: Bounds<Pixels>,
    pub item: Bounds<Pixels>,
    pub raio: f32,
}

pub(super) struct Arranjo {
    pub disposicao: Disposicao,
    pub largura: Pixels,
    pub vista: Vista,
    legenda: Legenda,
}

#[derive(Clone, Copy)]
pub(super) struct Olhar {
    pub area: Bounds<Pixels>,
    pub rolagem: f64,
}

impl Arranjo {
    pub fn novo(
        acervo: &dyn Acervo,
        largura: Pixels,
        coluna_minima: f32,
        vista: Vista,
        legenda: Legenda,
    ) -> Self {
        let util = f32::from(largura) - 2.0 * espaco::E12;
        let disposicao = match vista {
            Vista::Lista => Disposicao::em_lista(acervo.total(), util, LINHA),
            Vista::Mosaico | Vista::Grade => {
                let proporcoes =
                    (0..acervo.total()).map(|indice| vista.altura_por_largura(acervo, indice));
                Disposicao::com_legenda(
                    proporcoes,
                    util,
                    coluna_minima,
                    espaco::E12,
                    legenda.altura(),
                )
            }
        };
        Self {
            disposicao,
            largura,
            vista,
            legenda,
        }
    }

    pub fn largura_da_linha(&self) -> Pixels {
        self.largura - px(2.0 * espaco::E12)
    }

    pub fn mostra_selo(&self) -> bool {
        self.vista != Vista::Lista
    }

    pub fn tem_texto(&self) -> bool {
        self.vista == Vista::Lista || self.legenda == Legenda::Visivel
    }

    pub fn posto(&self, lugar: &Lugar, proporcao: f32, olhar: Olhar) -> Posto {
        let topo = (lugar.topo - olhar.rolagem) as f32 + espaco::E12;
        let origem = olhar.area.origin + point(px(lugar.x + espaco::E12), px(topo));
        let inteiro = Bounds::new(origem, size(px(lugar.largura), px(lugar.altura)));
        match self.vista {
            Vista::Mosaico | Vista::Grade => {
                let com_texto = size(
                    inteiro.size.width,
                    inteiro.size.height + px(self.legenda.altura()),
                );
                Posto {
                    foto: inteiro,
                    item: Bounds::new(origem, com_texto),
                    raio: raio::CONTROLE,
                }
            }
            Vista::Lista => Posto {
                foto: na_linha(inteiro, proporcao),
                item: inteiro,
                raio: raio::CELULA,
            },
        }
    }

    pub fn lugar_do_texto(&self, posto: &Posto) -> Bounds<Pixels> {
        match self.vista {
            Vista::Mosaico | Vista::Grade => Bounds::new(
                point(posto.foto.left(), posto.foto.bottom() + px(espaco::E4)),
                size(posto.foto.size.width, px(medida::ALTURA_DA_LEGENDA)),
            ),
            Vista::Lista => Bounds::from_corners(
                point(posto.item.left() + px(RECUO_DO_NOME), posto.item.top()),
                point(posto.item.right() - px(espaco::E8), posto.item.bottom()),
            ),
        }
    }
}

fn na_linha(linha: Bounds<Pixels>, proporcao: f32) -> Bounds<Pixels> {
    let (cabe, alta) = FOTO_NA_LINHA;
    let largura = (alta / proporcao).min(cabe);
    let altura = largura * proporcao;
    let origem = point(
        linha.left() + px(espaco::E4 + (cabe - largura) / 2.0),
        linha.center().y - px(altura / 2.0),
    );
    Bounds::new(origem, size(px(largura), px(altura)))
}

pub(super) fn a_caminho(de: Bounds<Pixels>, para: Bounds<Pixels>, andado: f32) -> Bounds<Pixels> {
    let eixo = |de: Pixels, para: Pixels| px(entre(f32::from(de), f32::from(para), andado));
    let lado = |de: Pixels, para: Pixels| {
        let encolheu = para < de && andado > 1.0;
        if encolheu { para } else { eixo(de, para) }
    };
    Bounds::new(
        point(eixo(de.left(), para.left()), eixo(de.top(), para.top())),
        size(
            lado(de.size.width, para.size.width),
            lado(de.size.height, para.size.height),
        ),
    )
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_foto_da_linha_cabe_e_guarda_a_proporcao() {
        let linha = Bounds::new(point(px(0.0), px(100.0)), size(px(500.0), px(36.0)));
        let deitada = na_linha(linha, 0.5);
        assert_eq!(deitada.size, size(px(40.0), px(20.0)));
        let em_pe = na_linha(linha, 2.0);
        assert_eq!(em_pe.size, size(px(14.0), px(28.0)));
        assert_eq!(em_pe.center().y, px(118.0));
    }

    #[test]
    fn no_caminho_a_foto_muda_de_lugar_e_de_tamanho_juntos() {
        let de = Bounds::new(point(px(0.0), px(0.0)), size(px(200.0), px(100.0)));
        let para = Bounds::new(point(px(100.0), px(50.0)), size(px(40.0), px(20.0)));
        let meio = a_caminho(de, para, 0.5);
        assert_eq!(meio.origin, point(px(50.0), px(25.0)));
        assert_eq!(meio.size, size(px(120.0), px(60.0)));
        assert_eq!(a_caminho(de, para, 1.0), para);
    }

    #[test]
    fn quem_encolhe_passa_do_lugar_mas_nao_do_tamanho() {
        let grande = Bounds::new(point(px(0.0), px(0.0)), size(px(200.0), px(100.0)));
        let pequena = Bounds::new(point(px(100.0), px(50.0)), size(px(14.0), px(28.0)));
        let indo = a_caminho(grande, pequena, 1.08);
        assert_eq!(indo.size, pequena.size);
        assert!(indo.left() > pequena.left());
        assert!(a_caminho(pequena, grande, 1.08).size.width > grande.size.width);
    }
}
