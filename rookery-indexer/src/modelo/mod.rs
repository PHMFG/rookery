mod arquivos;
mod camadas;
mod centros;
mod pesos;
mod texto;
mod visao;
mod vocabulario;

use std::cell::OnceCell;
use std::path::Path;

use candle_core::{Device, Error, Result, Tensor};
use objc2::rc::autoreleasepool;

use crate::imagem::Imagem;
use crate::{Falha, Leitor, Vetor};
pub use arquivos::conferir_modelo;
use centros::{Centros, Origem};
use pesos::Pesos;
use texto::{MAIOR_TEXTO, TorreDeTexto};
use visao::TorreDeVisao;
use vocabulario::Vocabulario;

const COMECO: u32 = 2;
const FIM: u32 = 1;
const COMECO_DA_IMAGEM: u32 = 255_999;
const FIM_DA_IMAGEM: u32 = 258_882;

type Pausa<'a> = &'a mut dyn FnMut() -> Result<()>;

pub struct Modelo {
    pesos: Pesos,
    vocabulario: Vocabulario,
    texto: TorreDeTexto,
    visao: OnceCell<TorreDeVisao>,
    centros: Centros,
}

impl Modelo {
    pub fn abrir(pasta: &Path) -> std::result::Result<Self, Falha> {
        let pesos = arquivos::PESOS.achar(pasta)?;
        let vocabulario = arquivos::VOCABULARIO.achar(pasta)?;
        Ok(autoreleasepool(|_| Self::carregar(&pesos, &vocabulario))?)
    }

    pub fn sem_centros(pasta: &Path) -> std::result::Result<Self, Falha> {
        Ok(Self {
            centros: Centros::NENHUM,
            ..Self::abrir(pasta)?
        })
    }

    fn carregar(pesos: &Path, vocabulario: &Path) -> Result<Self> {
        let pesos = Pesos::abrir(pesos, Device::new_metal(0)?)?;
        let vocabulario = Vocabulario::abrir(vocabulario)?;
        let texto = TorreDeTexto::abrir(&pesos)?;
        Ok(Self {
            pesos,
            vocabulario,
            texto,
            visao: OnceCell::new(),
            centros: Centros::do_modelo(),
        })
    }

    fn texto(&self, texto: &str, pausa: Pausa) -> Result<Vec<f32>> {
        let palavras = self.vocabulario.separar(texto, MAIOR_TEXTO);
        let entrada = TorreDeTexto::palavras(&self.pesos, &palavras)?;
        self.texto.resumir(&entrada, pausa)
    }

    fn imagem(&self, imagem: &Imagem, pausa: Pausa) -> Result<Vec<f32>> {
        let vista = self.visao()?.ver(&self.pesos, imagem, pausa)?;
        let antes = TorreDeTexto::palavras(&self.pesos, &[COMECO, COMECO_DA_IMAGEM])?;
        let depois = TorreDeTexto::palavras(&self.pesos, &[FIM_DA_IMAGEM, FIM])?;
        self.texto
            .resumir(&Tensor::cat(&[antes, vista, depois], 0)?, pausa)
    }

    fn visao(&self) -> Result<&TorreDeVisao> {
        if let Some(visao) = self.visao.get() {
            return Ok(visao);
        }
        let visao = TorreDeVisao::abrir(&self.pesos)?;
        Ok(self.visao.get_or_init(|| visao))
    }

    fn ler(
        &self,
        origem: Origem,
        leitura: impl FnOnce() -> Result<Vec<f32>>,
    ) -> std::result::Result<Vetor, Falha> {
        let mut numeros = autoreleasepool(|_| leitura())?;
        self.centros.tirar(origem, &mut numeros);
        Vetor::novo(&numeros)
            .ok_or_else(|| Falha::Ilegivel("o modelo não devolveu um vetor válido".into()))
    }

    fn terminar_e(&self, pausa: &mut dyn FnMut()) -> Result<()> {
        self.pesos.aparelho().synchronize()?;
        pausa();
        Ok(())
    }
}

impl Leitor for Modelo {
    fn ler_frase(&self, frase: &str) -> std::result::Result<Vetor, Falha> {
        let texto = format!("task: search result | query: {frase}");
        self.ler(Origem::Frase, || self.texto(&texto, &mut || Ok(())))
    }

    fn ler_texto(
        &self,
        titulo: Option<&str>,
        texto: &str,
        pausa: &mut dyn FnMut(),
    ) -> std::result::Result<Vetor, Falha> {
        let texto = format!("title: {} | text: {texto}", titulo.unwrap_or("none"));
        self.ler(Origem::Texto, || {
            self.texto(&texto, &mut || self.terminar_e(pausa))
        })
    }

    fn ler_imagem(
        &self,
        imagem: &Imagem,
        pausa: &mut dyn FnMut(),
    ) -> std::result::Result<Vetor, Falha> {
        self.ler(Origem::Imagem, || {
            self.imagem(imagem, &mut || self.terminar_e(pausa))
        })
    }
}

impl From<Error> for Falha {
    fn from(causa: Error) -> Self {
        Self::Modelo(causa.to_string())
    }
}
