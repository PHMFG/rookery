use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, Statement};

use crate::conexao::{
    Integridade, abrir_so_o_banco, caminho_das_miniaturas, caminho_do_banco, ensinar_funcoes,
    integridade, marcar_uso, usar_sozinho,
};
use crate::copia::copiar_banco;
use crate::historico::TEXTO_DO_ITEM;
use crate::paralelo::{Progresso, em_paralelo};
use crate::{Erro, Impressao, ItemId, Situacao, migracao, original};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rigor {
    Rapido,
    Completo,
}

impl Rigor {
    const fn pergunta(self) -> &'static str {
        match self {
            Self::Rapido => "PRAGMA quick_check(20)",
            Self::Completo => "PRAGMA integrity_check(20)",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problema {
    BancoDanificado,
    FormatoAntigo {
        versao: u32,
    },
    OriginalSumiu {
        impressao: Impressao,
        itens: usize,
        marcado: bool,
    },
    OriginalAlterado {
        impressao: Impressao,
        itens: usize,
        marcado: bool,
    },
    OriginalVoltou {
        impressao: Impressao,
    },
    ArquivoSemRegistro {
        caminho: PathBuf,
        bytes: u64,
    },
    EntradaAbandonada {
        caminho: PathBuf,
    },
    MiniaturasDanificadas,
    MiniaturaFaltando {
        impressao: Impressao,
    },
    MiniaturaSolta {
        impressao: Impressao,
    },
    BuscaDesatualizada,
}

impl Problema {
    pub const fn tem_conserto(&self) -> bool {
        !matches!(
            self,
            Self::OriginalSumiu { marcado: true, .. }
                | Self::OriginalAlterado { marcado: true, .. }
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Exame {
    pub problemas: Vec<Problema>,
    pub itens: usize,
    pub originais: usize,
    pub bytes: u64,
}

impl Exame {
    pub const fn tudo_bem(&self) -> bool {
        self.problemas.is_empty()
    }
}

struct Registro {
    extensao: String,
    bytes: u64,
    itens: usize,
    situacao: Situacao,
}

pub fn examinar(pasta: &Path, rigor: Rigor, progresso: Progresso<'_>) -> Result<Exame, Erro> {
    if !caminho_do_banco(pasta).is_file() {
        return Err(Erro::BibliotecaNaoEncontrada {
            caminho: pasta.to_path_buf(),
        });
    }
    let em_uso = usar_sozinho(pasta).is_err();
    let _uso = marcar_uso(pasta)?;
    examinar_sem_travar(pasta, rigor, em_uso, progresso)
}

pub(crate) fn examinar_sem_travar(
    pasta: &Path,
    rigor: Rigor,
    em_uso: bool,
    progresso: Progresso<'_>,
) -> Result<Exame, Erro> {
    let perdido = || Exame {
        problemas: vec![Problema::BancoDanificado],
        ..Exame::default()
    };
    let integridade = integridade(&caminho_do_banco(pasta), rigor.pergunta())?;
    if integridade == Integridade::Danificado {
        return Ok(perdido());
    }
    let conexao = abrir_so_o_banco(pasta)?;
    if migracao::sem_formato(&conexao)? && !nao_terminou_de_nascer(pasta, &conexao)? {
        return Ok(perdido());
    }
    let versao = match migracao::exigir_formato_atual(&conexao) {
        Ok(_) => None,
        Err(Erro::FormatoAntigo { biblioteca }) => Some(biblioteca),
        Err(outro) => return Err(outro),
    };
    if let Some(versao) = versao {
        return Ok(Exame {
            problemas: vec![Problema::FormatoAntigo { versao }],
            ..Exame::default()
        });
    }
    let registros = registros(&conexao)?;
    let mut exame = Exame {
        itens: conexao.query_row("SELECT count(*) FROM item", [], |linha| linha.get(0))?,
        originais: registros.len(),
        bytes: registros.values().map(|registro| registro.bytes).sum(),
        problemas: Vec::new(),
    };
    exame
        .problemas
        .extend(conferir_originais(pasta, &registros, rigor, progresso));
    if !em_uso {
        exame
            .problemas
            .extend(procurar_sobras(pasta, &registros, &conexao)?);
    }
    exame
        .problemas
        .extend(conferir_miniaturas(pasta, &registros, &conexao)?);
    if integridade == Integridade::SoABusca || !busca_em_dia(&conexao)? {
        exame.problemas.push(Problema::BuscaDesatualizada);
    }
    Ok(exame)
}

fn nao_terminou_de_nascer(pasta: &Path, conexao: &Connection) -> Result<bool, Erro> {
    let miniaturas = caminho_das_miniaturas(pasta);
    let miniaturas_sem_tabelas = !miniaturas.exists()
        || Connection::open(&miniaturas)
            .and_then(|conexao| sem_tabelas(&conexao))
            .unwrap_or(false);
    Ok(miniaturas_sem_tabelas && sem_tabelas(conexao)? && so_tem_arquivos(pasta)?)
}

fn sem_tabelas(conexao: &Connection) -> rusqlite::Result<bool> {
    conexao.query_row("SELECT count(*) = 0 FROM sqlite_schema", [], |linha| {
        linha.get(0)
    })
}

fn so_tem_arquivos(pasta: &Path) -> Result<bool, Erro> {
    for entrada in fs::read_dir(pasta).map_err(Erro::arquivo(pasta))? {
        let entrada = entrada.map_err(Erro::arquivo(pasta))?;
        let tipo = entrada.file_type().map_err(Erro::arquivo(pasta))?;
        if !tipo.is_file() && !entrada.file_name().to_string_lossy().starts_with('.') {
            return Ok(false);
        }
    }
    Ok(true)
}

fn registros(conexao: &Connection) -> Result<HashMap<Impressao, Registro>, Erro> {
    let mut consulta = conexao.prepare(
        "SELECT impressao, extensao, bytes, situacao,
                (SELECT count(*) FROM item WHERE item.impressao = conteudo.impressao)
         FROM conteudo",
    )?;
    let registros = consulta
        .query_map([], |linha| {
            Ok((
                linha.get(0)?,
                Registro {
                    extensao: linha.get(1)?,
                    bytes: linha.get(2)?,
                    situacao: Situacao::do_codigo(linha.get(3)?),
                    itens: linha.get(4)?,
                },
            ))
        })?
        .collect::<Result<_, _>>()?;
    Ok(registros)
}

fn conferir_originais(
    pasta: &Path,
    registros: &HashMap<Impressao, Registro>,
    rigor: Rigor,
    progresso: Progresso<'_>,
) -> Vec<Problema> {
    let mut lista: Vec<_> = registros.iter().collect();
    lista.sort_by_key(|(impressao, _)| impressao.to_string());
    em_paralelo(&lista, progresso, |(impressao, registro)| {
        let caminho = original::caminho(pasta, **impressao, &registro.extensao);
        let encontrado = olhar(&caminho, **impressao, registro.bytes, rigor);
        comparar(**impressao, registro, encontrado)
    })
    .into_iter()
    .flatten()
    .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Encontrado {
    Igual,
    Diferente,
    Nada,
}

fn olhar(caminho: &Path, impressao: Impressao, bytes: u64, rigor: Rigor) -> Encontrado {
    let Ok(dados) = fs::metadata(caminho) else {
        return Encontrado::Nada;
    };
    let igual = dados.len() == bytes
        && (rigor == Rigor::Rapido || original::inteiro(caminho, impressao, bytes));
    if igual {
        Encontrado::Igual
    } else {
        Encontrado::Diferente
    }
}

fn comparar(impressao: Impressao, registro: &Registro, encontrado: Encontrado) -> Option<Problema> {
    let marcado = registro.situacao;
    match encontrado {
        Encontrado::Igual if matches!(marcado, Situacao::Sumiu | Situacao::Alterado) => {
            Some(Problema::OriginalVoltou { impressao })
        }
        Encontrado::Igual => None,
        Encontrado::Nada => Some(Problema::OriginalSumiu {
            impressao,
            itens: registro.itens,
            marcado: marcado == Situacao::Sumiu,
        }),
        Encontrado::Diferente => Some(Problema::OriginalAlterado {
            impressao,
            itens: registro.itens,
            marcado: marcado == Situacao::Alterado,
        }),
    }
}

fn procurar_sobras(
    pasta: &Path,
    registros: &HashMap<Impressao, Registro>,
    conexao: &Connection,
) -> Result<Vec<Problema>, Erro> {
    let esperados: HashSet<PathBuf> = registros
        .iter()
        .map(|(impressao, registro)| original::caminho(pasta, *impressao, &registro.extensao))
        .collect();
    let a_apagar: HashSet<Impressao> = conexao
        .prepare("SELECT impressao FROM a_apagar")?
        .query_map([], |linha| linha.get(0))?
        .collect::<Result<_, _>>()?;
    let entrada = original::pasta_de_entrada(pasta);
    let mut sobras = Vec::new();
    let mut presente = conexao.prepare("SELECT 1 FROM conteudo WHERE impressao = ?1")?;
    for caminho in original::arquivos(&original::pasta_dos_originais(pasta)) {
        let impressao = impressao_no_nome(&caminho);
        let ja_apagado = impressao.is_some_and(|impressao| a_apagar.contains(&impressao));
        if caminho.starts_with(&entrada) || ja_apagado {
            sobras.push(Problema::EntradaAbandonada { caminho });
            continue;
        }
        let com_outro_nome = impressao
            .and_then(|impressao| Some((impressao, registros.get(&impressao)?)))
            .map(|(impressao, registro)| original::caminho(pasta, impressao, &registro.extensao))
            .is_some_and(|registrado| original::mesmo_arquivo(&registrado, &caminho));
        if esperados.contains(&caminho)
            || com_outro_nome
            || chegou_agora(impressao, registros, &mut presente)?
        {
            continue;
        }
        let bytes = fs::metadata(&caminho).map_or(0, |dados| dados.len());
        sobras.push(Problema::ArquivoSemRegistro { caminho, bytes });
    }
    Ok(sobras)
}

fn impressao_no_nome(caminho: &Path) -> Option<Impressao> {
    let nome = caminho.file_stem()?.to_str()?;
    Impressao::do_nome(&nome.to_ascii_lowercase())
}

fn chegou_agora(
    impressao: Option<Impressao>,
    registros: &HashMap<Impressao, Registro>,
    presente: &mut Statement<'_>,
) -> Result<bool, Erro> {
    match impressao {
        Some(impressao) if !registros.contains_key(&impressao) => Ok(presente.exists([impressao])?),
        _ => Ok(false),
    }
}

fn conferir_miniaturas(
    pasta: &Path,
    registros: &HashMap<Impressao, Registro>,
    conexao: &Connection,
) -> Result<Vec<Problema>, Erro> {
    let Some(presentes) = miniaturas_presentes(pasta) else {
        return Ok(vec![Problema::MiniaturasDanificadas]);
    };
    let com_previa: HashSet<Impressao> = conexao
        .prepare("SELECT impressao FROM conteudo WHERE largura > 0 AND situacao = 0")?
        .query_map([], |linha| linha.get(0))?
        .collect::<Result<_, _>>()?;
    let mut faltando: Vec<_> = com_previa.difference(&presentes).copied().collect();
    let mut soltas: Vec<_> = presentes
        .iter()
        .filter(|impressao| !registros.contains_key(impressao))
        .copied()
        .collect();
    faltando.sort_by_key(Impressao::to_string);
    soltas.sort_by_key(Impressao::to_string);
    Ok(faltando
        .into_iter()
        .map(|impressao| Problema::MiniaturaFaltando { impressao })
        .chain(
            soltas
                .into_iter()
                .map(|impressao| Problema::MiniaturaSolta { impressao }),
        )
        .collect())
}

fn miniaturas_presentes(pasta: &Path) -> Option<HashSet<Impressao>> {
    let caminho = caminho_das_miniaturas(pasta);
    if !caminho.is_file() {
        return Some(HashSet::new());
    }
    if integridade(&caminho, "PRAGMA quick_check(1)").ok()? != Integridade::Inteiro {
        return None;
    }
    let conexao = Connection::open(&caminho).ok()?;
    if !conexao.table_exists(Some("main"), "miniatura").ok()? {
        return Some(HashSet::new());
    }
    let mut consulta = conexao.prepare("SELECT impressao FROM miniatura").ok()?;
    consulta
        .query_map([], |linha| linha.get(0))
        .ok()?
        .collect::<Result<_, _>>()
        .ok()
}

fn busca_em_dia(conexao: &Connection) -> Result<bool, Erro> {
    let atrasados: usize = conexao.query_row(
        &format!(
            "SELECT count(*) FROM item LEFT JOIN texto ON texto.item = item.ordem
             WHERE texto.conteudo IS NOT {TEXTO_DO_ITEM}"
        ),
        [],
        |linha| linha.get(0),
    )?;
    if atrasados > 0 {
        return Ok(false);
    }
    let provisoria = std::env::temp_dir().join(format!("rookery-{}.db", ItemId::novo()));
    copiar_banco(conexao, &provisoria)?;
    let resposta = indice_responde(&provisoria);
    fs::remove_file(&provisoria).map_err(Erro::arquivo(&provisoria))?;
    Ok(resposta)
}

fn indice_responde(banco: &Path) -> bool {
    Connection::open(banco).is_ok_and(|conexao| {
        ensinar_funcoes(&conexao).is_ok()
            && conexao
                .execute(
                    "INSERT INTO busca (busca, rank) VALUES ('integrity-check', 1)",
                    [],
                )
                .is_ok()
    })
}
