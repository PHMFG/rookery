use std::ops::Range;

use crate::grapheme::{
    anterior, de_utf16, palavra_anterior, palavra_em, palavra_seguinte, para_utf16, seguinte,
};

const PASSOS_GUARDADOS: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Alvo {
    LetraAnterior,
    LetraSeguinte,
    PalavraAnterior,
    PalavraSeguinte,
    Inicio,
    Fim,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Alcance {
    Mover,
    Estender,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Retrato {
    texto: String,
    ancora: usize,
    cursor: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Grupo {
    #[default]
    Nenhum,
    Digitando,
    Apagando,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Linhas {
    #[default]
    Uma,
    Varias,
}

#[derive(Debug, Default)]
pub(crate) struct Edicao {
    linhas: Linhas,
    atual: Retrato,
    composicao: Option<Range<usize>>,
    antes: Vec<Retrato>,
    depois: Vec<Retrato>,
    grupo: Grupo,
}

impl Edicao {
    pub fn nova(texto: &str, linhas: Linhas) -> Self {
        let texto = linhas.arrumar(texto);
        let fim = texto.len();
        Self {
            linhas,
            atual: Retrato {
                texto,
                ancora: fim,
                cursor: fim,
            },
            ..Self::default()
        }
    }

    pub fn texto(&self) -> &str {
        &self.atual.texto
    }

    pub fn cursor(&self) -> usize {
        self.atual.cursor
    }

    pub fn selecao(&self) -> Range<usize> {
        let Retrato { ancora, cursor, .. } = self.atual;
        ancora.min(cursor)..ancora.max(cursor)
    }

    pub fn cursor_no_inicio(&self) -> bool {
        self.atual.cursor < self.atual.ancora
    }

    pub fn composicao(&self) -> Option<Range<usize>> {
        self.composicao.clone()
    }

    pub fn escolhido(&self) -> &str {
        &self.atual.texto[self.selecao()]
    }

    pub fn mover(&mut self, alvo: Alvo, alcance: Alcance) {
        let selecao = self.selecao();
        let destino = match (alvo, alcance) {
            (Alvo::LetraAnterior, Alcance::Mover) if !selecao.is_empty() => selecao.start,
            (Alvo::LetraSeguinte, Alcance::Mover) if !selecao.is_empty() => selecao.end,
            _ => self.destino(alvo),
        };
        self.ir_para(destino, alcance);
    }

    pub fn ir_para(&mut self, posicao: usize, alcance: Alcance) {
        self.encerrar_composicao();
        self.grupo = Grupo::Nenhum;
        self.atual.cursor = posicao;
        if alcance == Alcance::Mover {
            self.atual.ancora = posicao;
        }
    }

    pub fn escolher(&mut self, faixa: Range<usize>) {
        self.ir_para(faixa.start, Alcance::Mover);
        self.ir_para(faixa.end, Alcance::Estender);
    }

    pub fn escolher_tudo(&mut self) {
        self.escolher(0..self.atual.texto.len());
    }

    pub fn escolher_palavra(&mut self, posicao: usize) {
        self.escolher(palavra_em(self.texto(), posicao));
    }

    pub fn escrever(&mut self, faixa: Option<Range<usize>>, texto: &str) {
        let texto = self.linhas.arrumar(texto);
        let compondo = self.composicao.take();
        let continua = self.grupo == Grupo::Digitando
            && !(texto.starts_with(char::is_whitespace) && self.termina_palavra());
        if compondo.is_none() && !continua {
            self.guardar();
        }
        let faixa = faixa.or(compondo).unwrap_or_else(|| self.selecao());
        self.trocar(faixa, &texto);
        self.grupo = Grupo::Digitando;
    }

    pub fn colar(&mut self, texto: &str) {
        self.grupo = Grupo::Nenhum;
        self.escrever(None, texto);
        self.grupo = Grupo::Nenhum;
    }

    pub fn compor(
        &mut self,
        faixa: Option<Range<usize>>,
        texto: &str,
        escolhido: Option<Range<usize>>,
    ) {
        let texto = self.linhas.arrumar(texto);
        if self.composicao.is_none() && self.grupo != Grupo::Digitando {
            self.guardar();
        }
        let faixa = faixa
            .or_else(|| self.composicao.clone())
            .unwrap_or_else(|| self.selecao());
        let inicio = faixa.start;
        self.trocar(faixa, &texto);
        self.composicao = (!texto.is_empty()).then(|| inicio..inicio + texto.len());
        if let Some(escolhido) = escolhido {
            self.atual.ancora = inicio + de_utf16(&texto, escolhido.start);
            self.atual.cursor = inicio + de_utf16(&texto, escolhido.end);
        }
        self.grupo = Grupo::Digitando;
    }

    pub fn encerrar_composicao(&mut self) {
        self.composicao = None;
    }

    pub fn apagar(&mut self, alvo: Alvo) {
        let escolhida = self.selecao();
        let faixa = if escolhida.is_empty() {
            let destino = self.destino(alvo);
            destino.min(self.atual.cursor)..destino.max(self.atual.cursor)
        } else {
            escolhida
        };
        if faixa.is_empty() {
            return;
        }
        if self.grupo != Grupo::Apagando {
            self.guardar();
        }
        self.composicao = None;
        self.trocar(faixa, "");
        self.grupo = Grupo::Apagando;
    }

    pub fn desfazer(&mut self) -> bool {
        self.voltar_no_tempo(|edicao| (&mut edicao.antes, &mut edicao.depois))
    }

    pub fn refazer(&mut self) -> bool {
        self.voltar_no_tempo(|edicao| (&mut edicao.depois, &mut edicao.antes))
    }

    pub fn faixa_em_utf16(&self, faixa: &Range<usize>) -> Range<usize> {
        para_utf16(self.texto(), faixa.start)..para_utf16(self.texto(), faixa.end)
    }

    pub fn faixa_de_utf16(&self, faixa: &Range<usize>) -> Range<usize> {
        de_utf16(self.texto(), faixa.start)..de_utf16(self.texto(), faixa.end)
    }

    fn voltar_no_tempo(
        &mut self,
        pilhas: impl FnOnce(&mut Self) -> (&mut Vec<Retrato>, &mut Vec<Retrato>),
    ) -> bool {
        let atual = self.atual.clone();
        let (origem, destino) = pilhas(self);
        let Some(retrato) = origem.pop() else {
            return false;
        };
        destino.push(atual);
        self.atual = retrato;
        self.composicao = None;
        self.grupo = Grupo::Nenhum;
        true
    }

    fn guardar(&mut self) {
        self.depois.clear();
        if self.antes.len() == PASSOS_GUARDADOS {
            self.antes.remove(0);
        }
        self.antes.push(self.atual.clone());
    }

    fn trocar(&mut self, faixa: Range<usize>, texto: &str) {
        self.depois.clear();
        self.atual.cursor = faixa.start + texto.len();
        self.atual.ancora = self.atual.cursor;
        self.atual.texto.replace_range(faixa, texto);
    }

    fn termina_palavra(&self) -> bool {
        self.atual.texto[..self.atual.cursor].ends_with(|letra: char| !letra.is_whitespace())
    }

    fn destino(&self, alvo: Alvo) -> usize {
        let (texto, cursor) = (self.texto(), self.atual.cursor);
        match alvo {
            Alvo::LetraAnterior => anterior(texto, cursor),
            Alvo::LetraSeguinte => seguinte(texto, cursor),
            Alvo::PalavraAnterior => palavra_anterior(texto, cursor),
            Alvo::PalavraSeguinte => palavra_seguinte(texto, cursor),
            Alvo::Inicio => 0,
            Alvo::Fim => texto.len(),
        }
    }
}

impl Linhas {
    fn arrumar(self, texto: &str) -> String {
        let limpar = |letra: char| match (self, letra) {
            (Self::Varias, '\n' | '\r') => '\n',
            _ if letra.is_control() => ' ',
            _ => letra,
        };
        texto.replace("\r\n", "\n").chars().map(limpar).collect()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn digitada(texto: &str) -> Edicao {
        let mut edicao = Edicao::default();
        for letra in texto.chars() {
            edicao.escrever(None, letra.encode_utf8(&mut [0; 4]));
        }
        edicao
    }

    #[test]
    fn desfazer_tira_uma_palavra_por_vez() {
        let mut edicao = digitada("pasta de fotos");
        assert!(edicao.desfazer());
        assert_eq!(edicao.texto(), "pasta de");
        assert!(edicao.desfazer());
        assert_eq!(edicao.texto(), "pasta");
        assert!(edicao.refazer());
        assert_eq!(edicao.texto(), "pasta de");
    }

    #[test]
    fn desfazer_devolve_a_selecao_que_foi_trocada() {
        let mut edicao = Edicao::nova("uma foto", Linhas::Uma);
        edicao.escolher(0..3);
        edicao.escrever(None, "a");
        assert_eq!(edicao.texto(), "a foto");
        assert!(edicao.desfazer());
        assert_eq!((edicao.texto(), edicao.selecao()), ("uma foto", 0..3));
        assert!(!edicao.desfazer());
    }

    #[test]
    fn escrever_depois_de_desfazer_apaga_o_refazer() {
        let mut edicao = digitada("um dois");
        edicao.desfazer();
        edicao.escrever(None, "a");
        assert!(!edicao.refazer());
        assert_eq!(edicao.texto(), "uma");
    }

    #[test]
    fn acento_por_composicao_troca_o_sinal_pela_letra() {
        let mut edicao = digitada("av");
        edicao.compor(None, "~", Some(1..1));
        assert_eq!((edicao.texto(), edicao.composicao()), ("av~", Some(2..3)));
        edicao.escrever(None, "ã");
        assert_eq!((edicao.texto(), edicao.composicao()), ("avã", None));
        assert_eq!(edicao.cursor(), "avã".len());
        edicao.desfazer();
        assert_eq!(edicao.texto(), "");
    }

    #[test]
    fn apagar_remove_a_letra_inteira() {
        let mut edicao = Edicao::nova("ona\u{303}", Linhas::Uma);
        edicao.apagar(Alvo::LetraAnterior);
        assert_eq!(edicao.texto(), "on");
        edicao.apagar(Alvo::PalavraAnterior);
        assert_eq!(edicao.texto(), "");
        edicao.desfazer();
        assert_eq!(edicao.texto(), "ona\u{303}");
    }

    #[test]
    fn seta_sem_shift_fecha_a_selecao_na_ponta() {
        let mut edicao = Edicao::nova("abcd", Linhas::Uma);
        edicao.escolher(1..3);
        edicao.mover(Alvo::LetraAnterior, Alcance::Mover);
        assert_eq!(edicao.selecao(), 1..1);
        edicao.mover(Alvo::Fim, Alcance::Estender);
        assert_eq!((edicao.selecao(), edicao.escolhido()), (1..4, "bcd"));
        edicao.mover(Alvo::Inicio, Alcance::Estender);
        assert!(edicao.cursor_no_inicio());
        assert_eq!(edicao.selecao(), 0..1);
    }

    #[test]
    fn em_varias_linhas_a_quebra_colada_continua_quebra() {
        let mut edicao = Edicao::nova("", Linhas::Varias);
        edicao.colar("a\r\nb\rc\td");
        assert_eq!(edicao.texto(), "a\nb\nc d");
        edicao.apagar(Alvo::PalavraAnterior);
        assert_eq!(edicao.texto(), "a\nb\nc ");
    }

    #[test]
    fn quebra_de_linha_colada_vira_espaco() {
        let mut edicao = Edicao::default();
        edicao.colar("a\r\nb\tc");
        assert_eq!(edicao.texto(), "a b c");
    }

    #[test]
    fn colar_e_um_passo_separado_do_que_foi_digitado() {
        let mut edicao = digitada("a");
        edicao.colar("bc");
        edicao.escrever(None, "d");
        edicao.desfazer();
        assert_eq!(edicao.texto(), "abc");
        edicao.desfazer();
        assert_eq!(edicao.texto(), "a");
    }
}
