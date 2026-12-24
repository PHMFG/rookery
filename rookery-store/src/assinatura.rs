use image::imageops::{self, FilterType};
use image::{DynamicImage, Rgb, RgbImage};
use rusqlite::ToSql;
use rusqlite::types::{Assign, FromSql, FromSqlResult, ValueRef};

const LADO_DA_LUZ: usize = 16;
const LADO_DA_COR: usize = 4;
const LADO_DO_BLOCO: usize = 4;
const CASAS_DE_LUZ: usize = LADO_DA_LUZ * LADO_DA_LUZ;
const CASAS_DE_COR: usize = 2 * LADO_DA_COR * LADO_DA_COR;
const TAMANHO: usize = CASAS_DE_LUZ + CASAS_DE_COR;
const BLOCOS: usize = (LADO_DA_LUZ / LADO_DO_BLOCO).pow(2);
const CASAS_DO_BLOCO: i64 = (LADO_DO_BLOCO * LADO_DO_BLOCO) as i64;
const FUNDO_DO_TRANSPARENTE: f32 = 128.0;
const COR_NEUTRA: f32 = 128.0;

const DESENHO_DIFERENTE_EM_CENTESIMOS: i64 = 125;
const COR_DIFERENTE: i64 = 4;
pub(crate) const LUZ_DIFERENTE: u32 = 4 * CASAS_DE_LUZ as u32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Assinatura([u8; TAMANHO]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Esboco {
    pub luz: u32,
    blocos: [u16; BLOCOS],
}

impl Assinatura {
    pub fn da_imagem(imagem: &DynamicImage) -> Self {
        let imagem = sobre_o_fundo(imagem);
        let mut casas = [0; TAMANHO];
        let (luzes, cores) = casas.split_at_mut(CASAS_DE_LUZ);
        for (casa, ponto) in luzes.iter_mut().zip(reduzir(&imagem, LADO_DA_LUZ).pixels()) {
            *casa = luz(*ponto).round() as u8;
        }
        let (pares, _) = cores.as_chunks_mut::<2>();
        for (par, ponto) in pares.iter_mut().zip(reduzir(&imagem, LADO_DA_COR).pixels()) {
            let Rgb([vermelho, _, azul]) = *ponto;
            *par = [
                tinta(azul, luz(*ponto), 0.564),
                tinta(vermelho, luz(*ponto), 0.713),
            ];
        }
        Self(casas)
    }

    pub fn esboco(&self) -> Esboco {
        let mut blocos = [0; BLOCOS];
        for (posicao, casa) in self.0[..CASAS_DE_LUZ].iter().enumerate() {
            let (linha, coluna) = (posicao / LADO_DA_LUZ, posicao % LADO_DA_LUZ);
            let blocos_por_linha = LADO_DA_LUZ / LADO_DO_BLOCO;
            let bloco = linha / LADO_DO_BLOCO * blocos_por_linha + coluna / LADO_DO_BLOCO;
            blocos[bloco] += u16::from(*casa);
        }
        Esboco {
            luz: blocos.iter().copied().map(u32::from).sum(),
            blocos,
        }
    }

    pub fn parece(&self, outra: &Self) -> bool {
        let diferencas = |inicio: usize, fim: usize| {
            self.0[inicio..fim]
                .iter()
                .zip(&outra.0[inicio..fim])
                .map(|(uma, outra)| i64::from(*uma) - i64::from(*outra))
        };
        let cor: i64 = diferencas(CASAS_DE_LUZ, TAMANHO)
            .map(|casa| casa * casa)
            .sum();
        cor <= COR_DIFERENTE.pow(2) * CASAS_DE_COR as i64
            && mesmo_desenho(diferencas(0, CASAS_DE_LUZ), CASAS_DE_LUZ as i64, 1)
    }
}

impl Esboco {
    pub fn pode_parecer(&self, outro: &Self) -> bool {
        let diferencas = self
            .blocos
            .iter()
            .zip(&outro.blocos)
            .map(|(um, outro)| i64::from(*um) - i64::from(*outro));
        self.luz.abs_diff(outro.luz) <= LUZ_DIFERENTE
            && mesmo_desenho(diferencas, BLOCOS as i64, CASAS_DO_BLOCO)
    }
}

fn mesmo_desenho(diferencas: impl Iterator<Item = i64>, quantas: i64, casas: i64) -> bool {
    let (soma, quadrados) = diferencas.fold((0, 0), |(soma, quadrados), diferenca| {
        (soma + diferenca, quadrados + diferenca * diferenca)
    });
    let variacao = quantas * quadrados - soma * soma;
    variacao * 100 * 100 <= (DESENHO_DIFERENTE_EM_CENTESIMOS * casas * quantas).pow(2)
}

fn sobre_o_fundo(imagem: &DynamicImage) -> RgbImage {
    if !imagem.color().has_alpha() {
        return imagem.to_rgb8();
    }
    let imagem = imagem.to_rgba8();
    RgbImage::from_fn(imagem.width(), imagem.height(), |x, y| {
        let [vermelho, verde, azul, opacidade] = imagem.get_pixel(x, y).0;
        let opacidade = f32::from(opacidade) / 255.0;
        Rgb([vermelho, verde, azul].map(|canal| {
            (f32::from(canal) * opacidade + FUNDO_DO_TRANSPARENTE * (1.0 - opacidade)).round() as u8
        }))
    })
}

fn reduzir(imagem: &RgbImage, lado: usize) -> RgbImage {
    imageops::resize(imagem, lado as u32, lado as u32, FilterType::Triangle)
}

fn luz(Rgb([vermelho, verde, azul]): Rgb<u8>) -> f32 {
    0.299 * f32::from(vermelho) + 0.587 * f32::from(verde) + 0.114 * f32::from(azul)
}

fn tinta(canal: u8, luz: f32, peso: f32) -> u8 {
    (COR_NEUTRA + peso * (f32::from(canal) - luz)).round() as u8
}

impl ToSql for Assinatura {
    fn to_sql(&self, destino: Assign<'_>) -> rusqlite::Result<()> {
        destino.assign_transient_blob(self.0)
    }
}

impl FromSql for Assinatura {
    fn column_result(valor: ValueRef<'_>) -> FromSqlResult<Self> {
        <[u8; TAMANHO]>::column_result(valor).map(Self)
    }
}

#[cfg(test)]
mod testes {
    use image::{Rgba, RgbaImage};

    use super::*;

    fn assinar(cor: [u8; 3], pinta: impl Fn(u32, u32) -> bool) -> Assinatura {
        let imagem = RgbImage::from_fn(64, 64, |x, y| {
            Rgb(if pinta(x, y) { cor } else { [120, 120, 120] })
        });
        Assinatura::da_imagem(&DynamicImage::ImageRgb8(imagem))
    }

    #[test]
    fn o_esboco_nunca_descarta_o_que_se_parece() {
        for deslocamento in 0..12 {
            for tamanho in [3, 9, 27] {
                let uma = assinar([200, 180, 90], |x, y| (x + y) % tamanho < tamanho / 2);
                let outra = assinar([200, 180, 90], |x, y| {
                    (x + deslocamento / 4 + y) % tamanho < tamanho / 2
                });
                if uma.parece(&outra) {
                    assert!(uma.esboco().pode_parecer(&outra.esboco()));
                }
            }
        }
    }

    #[test]
    fn mesmo_desenho_com_outra_cor_nao_se_parece() {
        let listras = |_: u32, y: u32| y % 16 < 8;
        let (vermelha, azul) = (
            assinar([200, 60, 60], listras),
            assinar([60, 83, 200], listras),
        );
        assert!(vermelha.parece(&assinar([200, 60, 60], listras)));
        assert!(!vermelha.parece(&azul));
    }

    #[test]
    fn desenho_preto_e_desenho_branco_no_transparente_sao_diferentes() {
        let recorte = |cor: u8| {
            let imagem = RgbaImage::from_fn(64, 64, |x, _| {
                Rgba([cor, cor, cor, if x < 32 { 255 } else { 0 }])
            });
            Assinatura::da_imagem(&DynamicImage::ImageRgba8(imagem))
        };
        assert!(!recorte(0).parece(&recorte(255)));
        assert!(recorte(0).parece(&recorte(1)));
    }
}
