use std::collections::HashMap;

use rusqlite::{OptionalExtension, Row, params_from_iter};

use crate::leitura::entrada_da_linha;
use crate::{Consulta, Entrada, Erro, Leitor, Ordem};

const COLUNAS_DA_ENTRADA: usize = 6;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Nomes {
    letras: String,
    fins: Vec<u32>,
    formatos: Vec<u32>,
    conhecidos: Vec<String>,
}

impl Nomes {
    pub fn quantos(&self) -> usize {
        self.fins.len()
    }

    pub fn nome(&self, indice: usize) -> &str {
        let fim = |indice: usize| self.fins.get(indice).map(|fim| *fim as usize);
        let inicio = indice.checked_sub(1).map_or(Some(0), fim);
        inicio
            .zip(fim(indice))
            .and_then(|(inicio, fim)| self.letras.get(inicio..fim))
            .unwrap_or_default()
    }

    pub fn formato(&self, indice: usize) -> &str {
        self.formatos
            .get(indice)
            .and_then(|formato| self.conhecidos.get(*formato as usize))
            .map_or("", String::as_str)
    }
}

#[derive(Default)]
struct Ajuntador {
    nomes: Nomes,
    numeros: HashMap<String, u32>,
}

impl Ajuntador {
    fn por(&mut self, nome: &str, formato: &str) {
        let numero = match self.numeros.get(formato) {
            Some(numero) => *numero,
            None => self.conhecer(formato),
        };
        self.nomes.letras.push_str(nome);
        self.nomes.fins.push(self.nomes.letras.len() as u32);
        self.nomes.formatos.push(numero);
    }

    fn por_da_linha(&mut self, linha: &Row<'_>, coluna: usize) -> rusqlite::Result<()> {
        self.por(
            linha.get_ref(coluna)?.as_str()?,
            linha.get_ref(coluna + 1)?.as_str()?,
        );
        Ok(())
    }

    fn conhecer(&mut self, formato: &str) -> u32 {
        let numero = self.nomes.conhecidos.len() as u32;
        self.nomes.conhecidos.push(formato.to_owned());
        self.numeros.insert(formato.to_owned(), numero);
        numero
    }

    fn pronto(self) -> Nomes {
        let mut nomes = self.nomes;
        nomes.letras.shrink_to_fit();
        nomes.fins.shrink_to_fit();
        nomes.formatos.shrink_to_fit();
        nomes
    }
}

impl Leitor {
    pub fn nomes(&self, itens: impl IntoIterator<Item = Ordem>) -> Result<Nomes, Erro> {
        let instante = self.conexao.unchecked_transaction()?;
        let mut busca = instante.prepare_cached(
            "SELECT nome, extensao FROM item JOIN conteudo USING (impressao) WHERE ordem = ?1",
        )?;
        let mut nomes = Ajuntador::default();
        for ordem in itens {
            let achado = busca
                .query_row([ordem], |linha| nomes.por_da_linha(linha, 0))
                .optional()?;
            if achado.is_none() {
                nomes.por("", "");
            }
        }
        Ok(nomes.pronto())
    }

    pub fn procurar_com_nomes(&self, consulta: &Consulta) -> Result<(Vec<Entrada>, Nomes), Erro> {
        let pergunta = consulta.traduzir();
        let mut busca = self.conexao.prepare_cached(&format!(
            "SELECT item.ordem, largura, altura, conteudo.cor, tipo, situacao, nome, extensao
             FROM item JOIN conteudo USING (impressao) WHERE {} ORDER BY {}",
            pergunta.onde, pergunta.ordem
        ))?;
        let mut linhas = busca.query(params_from_iter(pergunta.valores))?;
        let (mut entradas, mut nomes) = (Vec::new(), Ajuntador::default());
        while let Some(linha) = linhas.next()? {
            entradas.push(entrada_da_linha(linha)?);
            nomes.por_da_linha(linha, COLUNAS_DA_ENTRADA)?;
        }
        entradas.shrink_to_fit();
        Ok((entradas, nomes.pronto()))
    }
}
