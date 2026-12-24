use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rusqlite::{Connection, OptionalExtension, params};

use crate::banco::Banco;
use crate::biblioteca::{
    Conteudo, SeForAntiga, avisar_donos, marcar_como_reposto, registrar_conteudo,
};
use crate::conexao::{apagar_miniaturas, ensinar_funcoes, usar_sozinho};
use crate::copia::{guardar_o_atual, guardar_o_danificado, melhor_copia, trocar_banco, voltar_a};
use crate::exame::{Exame, Problema, Rigor, examinar_sem_travar, miniaturas_presentes};
use crate::historico::Registro;
use crate::leitura::Acao;
use crate::paralelo::{Progresso, em_paralelo};
use crate::preparo::{Preparado, preparar, previa};
use crate::refazer::refazer_textos;
use crate::{
    Autor, Biblioteca, Efeito, Erro, Gesto, Impressao, ItemId, PastaId, Quais, Situacao, migracao,
    original,
};

const PASTA_DOS_RECUPERADOS: &str = "Recuperados";
const LETRAS_DO_NOME: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conserto {
    pub exame: Exame,
    pub copia: Option<PathBuf>,
    pub ficaram: Vec<PathBuf>,
}

pub fn consertar(
    pasta: &Path,
    autor: Autor,
    efeito: Efeito,
    progresso: Progresso<'_>,
) -> Result<Conserto, Erro> {
    if matches!(Banco::em(pasta)?, Banco::Ausente) {
        return Err(Erro::BibliotecaNaoEncontrada {
            caminho: pasta.to_path_buf(),
        });
    }
    let sozinho = Arc::new(usar_sozinho(pasta)?);
    let mut exame = examinar_sem_travar(pasta, Rigor::Completo, false, progresso)?;
    let precisa = exame.problemas.iter().any(Problema::tem_conserto);
    if efeito == Efeito::Simular || !precisa {
        return Ok(Conserto {
            exame,
            copia: None,
            ficaram: Vec::new(),
        });
    }
    let danificado = exame.problemas.contains(&Problema::BancoDanificado);
    let nao_nasceu = Problema::FormatoAntigo { versao: 0 };
    let mut copia = if danificado {
        voltar_a_uma_copia(pasta)?
    } else if exame.problemas.contains(&nao_nasceu) {
        None
    } else {
        Some(guardar_o_atual(pasta, "antes-do-conserto")?)
    };
    for problema in &exame.problemas {
        if let Problema::RecomecouVazia { copia } = problema {
            voltar_a(pasta, copia)?;
        }
    }
    if miniaturas_presentes(pasta).is_none() {
        apagar_miniaturas(pasta)?;
    }
    let mut biblioteca =
        Biblioteca::preparar_pasta(pasta.to_path_buf(), autor, sozinho, SeForAntiga::Atualizar)?;
    let so_apareceu_agora = exame.problemas.iter().any(|problema| {
        matches!(
            problema,
            Problema::FormatoAntigo { .. }
                | Problema::BancoDanificado
                | Problema::RecomecouVazia { .. }
        )
    });
    let alvos = if so_apareceu_agora {
        let resto = examinar_sem_travar(pasta, Rigor::Completo, false, progresso)?.problemas;
        exame.problemas.extend(resto.clone());
        resto
    } else {
        exame.problemas.clone()
    };
    let ficaram = biblioteca.resolver(&alvos)?;
    biblioteca.refazer_miniaturas(Quais::Faltando, progresso)?;
    if !danificado && alvos.is_empty() && !so_apareceu_agora {
        copia = None;
    }
    Ok(Conserto {
        exame,
        copia,
        ficaram,
    })
}

fn voltar_a_uma_copia(pasta: &Path) -> Result<Option<PathBuf>, Erro> {
    let guardado = guardar_o_danificado(pasta)?;
    if let Some((_, boa)) = melhor_copia(pasta)? {
        trocar_banco(pasta, &boa)?;
    } else {
        let mut novo = Connection::open_in_memory()?;
        ensinar_funcoes(&novo)?;
        migracao::atualizar(&mut novo, pasta)?;
        trocar_banco(pasta, &novo)?;
    }
    Ok(guardado)
}

struct Achado {
    preparado: Preparado,
    de: PathBuf,
}

impl Biblioteca {
    fn resolver(&mut self, problemas: &[Problema]) -> Result<Vec<PathBuf>, Erro> {
        if problemas.is_empty() {
            return Ok(Vec::new());
        }
        let (achados, mut ficaram) = self.ler_achados(problemas)?;
        let voltaram = self.ler_os_que_voltaram(problemas)?;
        let (pasta, app) = (self.pasta.clone(), self.autor.app.clone());
        let lidos: Vec<&Preparado> = achados
            .iter()
            .map(|achado| &achado.preparado)
            .chain(&voltaram)
            .collect();
        self.gravar_miniaturas(&lidos)?;
        self.operar(Gesto::Consertar, |registro| {
            if problemas.contains(&Problema::BuscaDesatualizada) {
                refazer_textos(registro.transacao)?;
            }
            for problema in problemas {
                marcar(registro, problema)?;
            }
            for preparado in &voltaram {
                marcar_como_reposto(registro, preparado)?;
            }
            registrar_achados(registro, &pasta, &app, &achados)
        })?;
        ficaram.extend(self.tirar_sobras(problemas, &achados)?);
        Ok(ficaram)
    }

    fn ler_achados(&self, problemas: &[Problema]) -> Result<(Vec<Achado>, Vec<PathBuf>), Erro> {
        let caminhos: Vec<&PathBuf> = problemas
            .iter()
            .filter_map(|problema| match problema {
                Problema::ArquivoSemRegistro { caminho, .. } => Some(caminho),
                _ => None,
            })
            .collect();
        let pasta = &self.pasta;
        let lidos = em_paralelo(&caminhos, &|_, _| {}, |caminho| {
            (caminho.to_path_buf(), preparar(pasta, caminho))
        });
        let (mut achados, mut ilegiveis) = (Vec::new(), Vec::new());
        for (de, lido) in lidos {
            match lido {
                Ok(preparado) => achados.push(Achado { preparado, de }),
                Err(Erro::Arquivo { .. }) => ilegiveis.push(de),
                Err(erro) => return Err(erro),
            }
        }
        Ok((achados, ilegiveis))
    }

    fn ler_os_que_voltaram(&self, problemas: &[Problema]) -> Result<Vec<Preparado>, Erro> {
        problemas
            .iter()
            .filter_map(|problema| match problema {
                Problema::OriginalVoltou { impressao } => Some(*impressao),
                _ => None,
            })
            .map(|impressao| self.reler(impressao))
            .collect()
    }

    fn reler(&self, impressao: Impressao) -> Result<Preparado, Erro> {
        let extensao: String = self.conexao.query_row(
            "SELECT extensao FROM conteudo WHERE impressao = ?1",
            [impressao],
            |linha| linha.get(0),
        )?;
        Ok(Preparado {
            previa: previa(&original::caminho(&self.pasta, impressao, &extensao)),
            impressao,
            extensao,
            bytes: 0,
            nome: String::new(),
            na_biblioteca: true,
        })
    }

    fn tirar_sobras(
        &self,
        problemas: &[Problema],
        achados: &[Achado],
    ) -> Result<Vec<PathBuf>, Erro> {
        let mut sobras: Vec<&Path> = Vec::new();
        for problema in problemas {
            match problema {
                Problema::EntradaAbandonada { caminho } => sobras.push(caminho),
                Problema::MiniaturaSolta { impressao } => {
                    self.conexao.execute(
                        "DELETE FROM miniaturas.miniatura WHERE impressao = ?1",
                        [impressao],
                    )?;
                }
                _ => {}
            }
        }
        for achado in achados {
            let registrado = self.caminho_registrado(achado.preparado.impressao)?;
            let guardado = original::calcular(&registrado)
                .is_ok_and(|(presente, _)| presente == achado.preparado.impressao);
            if guardado && !original::mesmo_arquivo(&registrado, &achado.de) {
                sobras.push(&achado.de);
            }
        }
        Ok(sobras
            .into_iter()
            .filter(|sobra| fs::remove_file(sobra).is_err() && sobra.exists())
            .map(Path::to_path_buf)
            .collect())
    }

    fn caminho_registrado(&self, impressao: Impressao) -> Result<PathBuf, Erro> {
        let extensao: String = self.conexao.query_row(
            "SELECT extensao FROM conteudo WHERE impressao = ?1",
            [impressao],
            |linha| linha.get(0),
        )?;
        Ok(original::caminho(&self.pasta, impressao, &extensao))
    }
}

fn marcar(registro: &Registro<'_>, problema: &Problema) -> Result<(), Erro> {
    let (impressao, situacao) = match problema {
        Problema::OriginalSumiu { impressao, .. } => (impressao, Situacao::Sumiu),
        Problema::OriginalAlterado { impressao, .. } => (impressao, Situacao::Alterado),
        _ => return Ok(()),
    };
    registro.transacao.execute(
        "UPDATE conteudo SET situacao = ?2 WHERE impressao = ?1",
        params![impressao, situacao.codigo()],
    )?;
    avisar_donos(registro, *impressao, Acao::Mudou)
}

fn registrar_achados(
    registro: &Registro<'_>,
    pasta: &Path,
    app: &str,
    achados: &[Achado],
) -> Result<(), Erro> {
    let mut recuperados = None;
    for achado in achados {
        let conteudo = registrar_conteudo(registro, pasta, &achado.preparado)?;
        if conteudo == Conteudo::Repetido {
            continue;
        }
        let destino = match recuperados {
            Some(destino) => destino,
            None => *recuperados.insert(pasta_dos_recuperados(registro)?),
        };
        let item = ItemId::novo();
        registro.transacao.execute(
            "INSERT INTO item (id, impressao, nome, origem, guardado_em)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                item,
                achado.preparado.impressao,
                nome_do_recuperado(&achado.preparado),
                app,
                registro.agora
            ],
        )?;
        registro.transacao.execute(
            "INSERT INTO item_pasta (item, pasta) SELECT ordem, ?2 FROM item WHERE id = ?1",
            params![item, destino],
        )?;
        registro.refazer_texto(item)?;
        registro.anotar(item, Acao::Guardou)?;
    }
    Ok(())
}

fn nome_do_recuperado(preparado: &Preparado) -> String {
    let codigo = preparado.impressao.to_string();
    let curto = &codigo[..LETRAS_DO_NOME];
    if preparado.extensao.is_empty() {
        curto.to_owned()
    } else {
        format!("{curto}.{}", preparado.extensao)
    }
}

fn pasta_dos_recuperados(registro: &Registro<'_>) -> Result<PastaId, Erro> {
    let presente = registro
        .transacao
        .query_row(
            "SELECT id FROM pasta WHERE nome = ?1 AND mae IS NULL AND lixeira_em IS NULL",
            [PASTA_DOS_RECUPERADOS],
            |linha| linha.get(0),
        )
        .optional()?;
    if let Some(presente) = presente {
        return Ok(presente);
    }
    let nova = PastaId::novo();
    registro.transacao.execute(
        "INSERT INTO pasta (id, mae, nome, criada_em) VALUES (?1, NULL, ?2, ?3)",
        params![nova, PASTA_DOS_RECUPERADOS, registro.agora],
    )?;
    registro.anotar_organizacao()?;
    Ok(nova)
}
