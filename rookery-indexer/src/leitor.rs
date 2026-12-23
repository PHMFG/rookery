use crate::imagem::Imagem;
use crate::{Falha, Vetor};

pub trait Leitor {
    fn ler_frase(&self, frase: &str) -> Result<Vetor, Falha>;

    fn ler_texto(
        &self,
        titulo: Option<&str>,
        texto: &str,
        pausa: &mut dyn FnMut(),
    ) -> Result<Vetor, Falha>;

    fn ler_imagem(&self, imagem: &Imagem, pausa: &mut dyn FnMut()) -> Result<Vetor, Falha>;
}
