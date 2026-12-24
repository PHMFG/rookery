use std::cmp::Reverse;
use std::collections::HashSet;

use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, params};

use crate::anotacao::copiar_anotacoes;
use crate::assinatura::{Assinatura, Esboco, LUZ_DIFERENTE};
use crate::conexao::TABELA_DAS_ASSINATURAS;
use crate::historico::Registro;
use crate::leitura::Acao;
use crate::organizacao::exigir;
use crate::paralelo::{Progresso, em_paralelo};
use crate::{Biblioteca, Efeito, Entrada, Erro, Gesto, Impressao, ItemId, Leitor, Tipo};

const LOTE: usize = 256;
const PROPORCAO_DIFERENTE: f32 = 0.02;
const ENTRE_BLOCOS: &str = "\n\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeticao {
    Iguais,
    Parecidos,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repetidos {
    pub repeticao: Repeticao,
    pub itens: Vec<Entrada>,
}

struct Rosto {
    impressao: Impressao,
    pontos: u64,
    proporcao: f32,
    esboco: Esboco,
}

impl Leitor {
    pub fn repetidos(&self) -> Result<Vec<Repetidos>, Erro> {
        let instante = self.conexao.unchecked_transaction()?;
        let mut grupos = parecidos(&instante)?;
        let juntos: HashSet<Impressao> = grupos.iter().flatten().copied().collect();
        grupos.extend(
            com_mais_de_um_item(&instante)?
                .into_iter()
                .filter(|impressao| !juntos.contains(impressao))
                .map(|impressao| vec![impressao]),
        );
        let mut repetidos = grupos
            .into_iter()
            .map(|conteudos| self.ler_grupo(&conteudos))
            .collect::<Result<Vec<_>, _>>()?;
        repetidos.sort_by_key(|grupo| Reverse(grupo.itens.iter().map(|item| item.ordem).max()));
        Ok(repetidos)
    }

    fn ler_grupo(&self, conteudos: &[Impressao]) -> Result<Repetidos, Erro> {
        let mut itens = Vec::new();
        for impressao in conteudos {
            self.entradas(
                "item.impressao = ? AND item.lixeira_em IS NULL",
                "item.ordem",
                vec![Value::Blob(impressao.bytes().to_vec())],
                |entrada| itens.push(entrada),
            )?;
        }
        itens.sort_by_key(|item| (Reverse(pontos(item)), item.ordem));
        Ok(Repetidos {
            repeticao: match conteudos {
                [_] => Repeticao::Iguais,
                _ => Repeticao::Parecidos,
            },
            itens,
        })
    }
}

fn pontos(item: &Entrada) -> u32 {
    u32::from(item.largura) * u32::from(item.altura)
}

fn com_mais_de_um_item(conexao: &Connection) -> Result<Vec<Impressao>, Erro> {
    let impressoes = conexao
        .prepare_cached(
            "SELECT impressao FROM item WHERE lixeira_em IS NULL
             GROUP BY impressao HAVING count(*) > 1",
        )?
        .query_map([], |linha| linha.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(impressoes)
}

fn parecidos(conexao: &Connection) -> Result<Vec<Vec<Impressao>>, Erro> {
    if !tem_assinaturas(conexao)? {
        return Ok(Vec::new());
    }
    let mut comparacao = Comparacao::nova(conexao)?;
    let mut maiores: Vec<usize> = (0..comparacao.rostos.len()).collect();
    maiores.sort_by_key(|rosto| Reverse(comparacao.rostos[*rosto].pontos));
    let mut grupos = Vec::new();
    for maior in maiores {
        if comparacao.vistos[maior] {
            continue;
        }
        let grupo = comparacao.tirar_grupo(maior)?;
        if grupo.len() > 1 {
            grupos.push(grupo);
        }
    }
    Ok(grupos)
}

struct Comparacao<'a> {
    conexao: &'a Connection,
    rostos: Vec<Rosto>,
    vistos: Vec<bool>,
    lidas: Vec<Option<Box<Assinatura>>>,
}

impl<'a> Comparacao<'a> {
    fn nova(conexao: &'a Connection) -> Result<Self, Erro> {
        let rostos = ler_rostos(conexao)?;
        Ok(Self {
            conexao,
            vistos: vec![false; rostos.len()],
            lidas: vec![None; rostos.len()],
            rostos,
        })
    }

    fn tirar_grupo(&mut self, maior: usize) -> Result<Vec<Impressao>, Erro> {
        self.vistos[maior] = true;
        let mut grupo = vec![maior];
        for candidato in self.candidatos(maior) {
            if self.se_parecem(maior, candidato)? {
                self.vistos[candidato] = true;
                grupo.push(candidato);
            }
        }
        Ok(grupo
            .into_iter()
            .map(|rosto| self.rostos[rosto].impressao)
            .collect())
    }

    fn candidatos(&self, maior: usize) -> Vec<usize> {
        let alvo = &self.rostos[maior];
        let luz = alvo.esboco.luz;
        let inicio = self
            .rostos
            .partition_point(|rosto| rosto.esboco.luz + LUZ_DIFERENTE < luz);
        self.rostos[inicio..]
            .iter()
            .zip(inicio..)
            .take_while(|(rosto, _)| rosto.esboco.luz <= luz + LUZ_DIFERENTE)
            .filter(|(rosto, posicao)| !self.vistos[*posicao] && alvo.pode_ser_copia(rosto))
            .map(|(_, posicao)| posicao)
            .collect()
    }

    fn se_parecem(&mut self, um: usize, outro: usize) -> Result<bool, Erro> {
        for rosto in [um, outro] {
            if self.lidas[rosto].is_none() {
                let assinatura = ler_assinatura(self.conexao, self.rostos[rosto].impressao)?;
                self.lidas[rosto] = Some(Box::new(assinatura));
            }
        }
        Ok(self.lidas[um]
            .as_ref()
            .zip(self.lidas[outro].as_ref())
            .is_some_and(|(uma, outra)| uma.parece(outra)))
    }
}

impl Rosto {
    fn pode_ser_copia(&self, outro: &Self) -> bool {
        (self.proporcao - outro.proporcao).abs() <= PROPORCAO_DIFERENTE
            && self.esboco.pode_parecer(&outro.esboco)
    }
}

fn tem_assinaturas(conexao: &Connection) -> rusqlite::Result<bool> {
    conexao
        .prepare_cached("SELECT 1 FROM miniaturas.sqlite_schema WHERE name = 'assinatura'")?
        .exists([])
}

fn ler_rostos(conexao: &Connection) -> Result<Vec<Rosto>, Erro> {
    let mut rostos: Vec<Rosto> = conexao
        .prepare_cached(
            "SELECT impressao, largura, altura, assinatura.dados
             FROM conteudo JOIN miniaturas.assinatura USING (impressao)
             WHERE tipo = ?1 AND largura > 0 AND altura > 0
               AND EXISTS (SELECT 1 FROM item
                           WHERE item.impressao = conteudo.impressao AND lixeira_em IS NULL)",
        )?
        .query_map([Tipo::Imagem.codigo()], |linha| {
            let (largura, altura): (u32, u32) = (linha.get(1)?, linha.get(2)?);
            Ok(Rosto {
                impressao: linha.get(0)?,
                pontos: u64::from(largura) * u64::from(altura),
                proporcao: (largura as f32 / altura as f32).ln(),
                esboco: linha.get::<_, Assinatura>(3)?.esboco(),
            })
        })?
        .collect::<Result<_, _>>()?;
    rostos.sort_by_key(|rosto| rosto.esboco.luz);
    Ok(rostos)
}

fn ler_assinatura(conexao: &Connection, impressao: Impressao) -> Result<Assinatura, Erro> {
    let assinatura = conexao
        .prepare_cached("SELECT dados FROM miniaturas.assinatura WHERE impressao = ?1")?
        .query_row([impressao], |linha| linha.get(0))?;
    Ok(assinatura)
}

impl Biblioteca {
    pub fn preparar_repetidos(&mut self, progresso: Progresso<'_>) -> Result<usize, Erro> {
        if !tem_assinaturas(&self.conexao)? {
            self.conexao.execute_batch(TABELA_DAS_ASSINATURAS)?;
        }
        let faltam = self.sem_assinatura()?;
        if self.efeito == Efeito::Simular {
            return Ok(faltam.len());
        }
        let mut feitas = 0;
        for (numero, lote) in faltam.chunks(LOTE).enumerate() {
            let avancar = |feitos: usize, _: usize| progresso(numero * LOTE + feitos, faltam.len());
            let miniaturas = self.ler_miniaturas(lote)?;
            let prontas: Vec<_> = em_paralelo(&miniaturas, &avancar, |(impressao, dados)| {
                let imagem = image::load_from_memory(dados).ok()?;
                Some((*impressao, Assinatura::da_imagem(&imagem)))
            })
            .into_iter()
            .flatten()
            .collect();
            feitas += prontas.len();
            self.mexer_nas_miniaturas(|transacao| {
                prontas.iter().try_for_each(|(impressao, assinatura)| {
                    gravar_assinatura(transacao, *impressao, assinatura)
                })
            })?;
        }
        Ok(feitas)
    }

    fn sem_assinatura(&self) -> Result<Vec<Impressao>, Erro> {
        let faltam = self
            .conexao
            .prepare(
                "SELECT impressao FROM conteudo JOIN miniaturas.miniatura USING (impressao)
                 WHERE tipo = ?1
                   AND impressao NOT IN (SELECT impressao FROM miniaturas.assinatura)",
            )?
            .query_map([Tipo::Imagem.codigo()], |linha| linha.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(faltam)
    }

    fn ler_miniaturas(&self, impressoes: &[Impressao]) -> Result<Vec<(Impressao, Vec<u8>)>, Erro> {
        let mut ler = self
            .conexao
            .prepare_cached("SELECT dados FROM miniaturas.miniatura WHERE impressao = ?1")?;
        let mut miniaturas = Vec::with_capacity(impressoes.len());
        for impressao in impressoes {
            let dados = ler
                .query_row([impressao], |linha| linha.get(0))
                .optional()?;
            miniaturas.extend(dados.map(|dados| (*impressao, dados)));
        }
        Ok(miniaturas)
    }

    pub fn juntar(&mut self, fica: ItemId, repetidos: &[ItemId]) -> Result<(), Erro> {
        self.operar(Gesto::Juntar, |registro| {
            exigir_fora_da_lixeira(registro, fica)?;
            for sai in repetidos.iter().filter(|item| **item != fica) {
                exigir(
                    registro
                        .transacao
                        .prepare_cached(
                            "UPDATE item SET lixeira_em = ?2
                             WHERE id = ?1 AND lixeira_em IS NULL",
                        )?
                        .execute(params![sai, registro.agora])?,
                )?;
                for soma in SOMAS {
                    registro
                        .transacao
                        .prepare_cached(soma)?
                        .execute(params![fica, sai])?;
                }
                somar_notas(registro, fica, *sai)?;
                copiar_anotacoes(registro, *sai, fica)?;
                registro.anotar(*sai, Acao::FoiParaLixeira)?;
            }
            registro.refazer_texto(fica)?;
            registro.anotar(fica, Acao::Mudou)
        })
    }
}

const SOMAS: [&str; 3] = [
    "INSERT OR IGNORE INTO item_pasta (item, pasta)
     SELECT (SELECT ordem FROM item WHERE id = ?1), pasta FROM item_pasta
     WHERE item = (SELECT ordem FROM item WHERE id = ?2)",
    "INSERT OR IGNORE INTO item_etiqueta (item, etiqueta)
     SELECT (SELECT ordem FROM item WHERE id = ?1), etiqueta FROM item_etiqueta
     WHERE item = (SELECT ordem FROM item WHERE id = ?2)",
    "UPDATE item SET
         avaliacao = max(item.avaliacao, outro.avaliacao),
         endereco = CASE item.endereco WHEN '' THEN outro.endereco ELSE item.endereco END
     FROM item AS outro WHERE item.id = ?1 AND outro.id = ?2",
];

fn somar_notas(registro: &Registro<'_>, fica: ItemId, sai: ItemId) -> Result<(), Erro> {
    let (uma, outra): (String, String) = registro
        .transacao
        .prepare_cached(
            "SELECT fica.nota, sai.nota FROM item AS fica, item AS sai
             WHERE fica.id = ?1 AND sai.id = ?2",
        )?
        .query_row(params![fica, sai], |linha| {
            Ok((linha.get(0)?, linha.get(1)?))
        })?;
    registro
        .transacao
        .prepare_cached("UPDATE item SET nota = ?2 WHERE id = ?1")?
        .execute(params![fica, nota_dos_dois(uma, outra)])?;
    Ok(())
}

fn nota_dos_dois(uma: String, outra: String) -> String {
    if tem_o_bloco(&uma, &outra) {
        uma
    } else if tem_o_bloco(&outra, &uma) {
        outra
    } else {
        format!("{uma}{ENTRE_BLOCOS}{outra}")
    }
}

fn tem_o_bloco(nota: &str, bloco: &str) -> bool {
    let cercar = |texto: &str| format!("{ENTRE_BLOCOS}{texto}{ENTRE_BLOCOS}");
    bloco.is_empty() || cercar(nota).contains(&cercar(bloco))
}

fn exigir_fora_da_lixeira(registro: &Registro<'_>, item: ItemId) -> Result<(), Erro> {
    let presente = registro
        .transacao
        .prepare_cached("SELECT 1 FROM item WHERE id = ?1 AND lixeira_em IS NULL")?
        .exists([item])?;
    exigir(usize::from(presente))
}

pub(crate) fn gravar_assinatura(
    conexao: &Connection,
    impressao: Impressao,
    assinatura: &Assinatura,
) -> rusqlite::Result<()> {
    if !tem_assinaturas(conexao)? {
        return Ok(());
    }
    conexao
        .prepare_cached(
            "INSERT OR IGNORE INTO miniaturas.assinatura (impressao, dados)
             SELECT impressao, ?2 FROM miniaturas.miniatura WHERE impressao = ?1",
        )?
        .execute(params![impressao, assinatura])?;
    Ok(())
}
