use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rusqlite::{Connection, OptionalExtension, params};

use crate::backup::{
    CopiaDoBanco, Volta, apagar_miniaturas_de_lado, guardar_o_atual, guardar_o_danificado,
    melhor_volta, por_miniaturas_de_lado, trocar_banco, voltar_a,
};
use crate::check::{Exame, Problema, Rigor, examinar_sem_travar, miniaturas_presentes};
use crate::connection::{ESPERA_DO_EXAME, ensinar_funcoes, usar_sozinho};
use crate::database::Banco;
use crate::history::Registro;
use crate::library::{
    Conteudo, SeForAntiga, avisar_donos, marcar_como_reposto, registrar_conteudo,
};
use crate::parallel::{Progresso, em_paralelo};
use crate::prepare::{Preparado, preparar, previa};
use crate::reader::Acao;
use crate::rebuild::refazer_textos;
use crate::rescued::MiniaturasSalvas;
use crate::{
    Autor, Biblioteca, Efeito, Erro, Gesto, Impressao, ItemId, PastaId, Quais, Situacao, migration,
    original,
};

const PASTA_DOS_RECUPERADOS: &str = "Recuperados";
const LETRAS_DO_NOME: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conserto {
    pub exame: Exame,
    pub copia: Option<PathBuf>,
    pub volta: Option<Volta>,
    pub miniaturas_de_lado: Option<PathBuf>,
    pub miniaturas_salvas: Option<MiniaturasSalvas>,
    pub ficaram: Vec<PathBuf>,
}

pub fn consertar(
    pasta: &Path,
    autor: Autor,
    efeito: Efeito,
    progresso: Progresso<'_>,
) -> Result<Conserto, Erro> {
    if matches!(Banco::em(pasta, ESPERA_DO_EXAME)?, Banco::Ausente) {
        return Err(Erro::BibliotecaNaoEncontrada {
            caminho: pasta.to_path_buf(),
        });
    }
    let sozinho = Arc::new(usar_sozinho(pasta)?);
    let mut exame = examinar_sem_travar(pasta, Rigor::Completo, false, progresso)?;
    let volta = o_que_volta(pasta, &exame)?;
    let so_apareceu_agora = exame.problemas.iter().any(|problema| {
        matches!(
            problema,
            Problema::FormatoAntigo { .. }
                | Problema::BancoDanificado
                | Problema::RecomecouVazia { .. }
        )
    });
    let miniaturas_danificadas = exame.problemas.contains(&Problema::MiniaturasDanificadas)
        || so_apareceu_agora && miniaturas_presentes(pasta)?.is_none();
    let precisa = exame.problemas.iter().any(Problema::tem_conserto);
    if efeito == Efeito::Simular || !precisa {
        return Ok(Conserto {
            exame,
            copia: None,
            volta,
            miniaturas_de_lado: None,
            miniaturas_salvas: None,
            ficaram: Vec::new(),
        });
    }
    let danificado = exame.problemas.contains(&Problema::BancoDanificado);
    let nao_nasceu = Problema::FormatoAntigo { versao: 0 };
    let mut copia = if danificado {
        guardar_o_danificado(pasta)?
    } else if exame.problemas.contains(&nao_nasceu) {
        None
    } else {
        Some(guardar_o_atual(pasta, "antes-do-conserto")?)
    };
    if let Some(volta) = &volta {
        trocar_pela_volta(pasta, volta)?;
    }
    let mut miniaturas_de_lado = miniaturas_danificadas
        .then(|| por_miniaturas_de_lado(pasta))
        .transpose()?;
    let mut biblioteca =
        Biblioteca::preparar_pasta(pasta.to_path_buf(), autor, sozinho, SeForAntiga::Atualizar)?;
    let alvos = if so_apareceu_agora {
        let resto = examinar_sem_travar(pasta, Rigor::Completo, false, progresso)?.problemas;
        exame.problemas.extend(resto.clone());
        resto
    } else {
        exame.problemas.clone()
    };
    let ficaram = biblioteca.resolver(&alvos)?;
    let miniaturas_salvas = biblioteca.limpar_miniaturas_soltas(&alvos)?;
    biblioteca.refazer_miniaturas(Quais::Faltando, progresso)?;
    let sem_original = |problema: &Problema| {
        matches!(
            problema,
            Problema::OriginalSumiu { .. } | Problema::OriginalAlterado { .. }
        )
    };
    if volta.is_none()
        && !exame.problemas.iter().any(sem_original)
        && let Some(de_lado) = miniaturas_de_lado.take()
    {
        apagar_miniaturas_de_lado(&de_lado)?;
    }
    if !danificado && alvos.is_empty() && !so_apareceu_agora {
        copia = None;
    }
    Ok(Conserto {
        exame,
        copia,
        volta,
        miniaturas_de_lado,
        miniaturas_salvas,
        ficaram,
    })
}

fn o_que_volta(pasta: &Path, exame: &Exame) -> Result<Option<Volta>, Erro> {
    if exame.problemas.contains(&Problema::BancoDanificado) {
        return melhor_volta(pasta).map(Some);
    }
    Ok(exame.problemas.iter().find_map(|problema| match problema {
        Problema::RecomecouVazia { copia } => Some(Volta::Copia(copia.clone())),
        _ => None,
    }))
}

fn trocar_pela_volta(pasta: &Path, volta: &Volta) -> Result<(), Erro> {
    match volta {
        Volta::Copia(CopiaDoBanco { caminho, .. }) | Volta::CopiaVazia(caminho) => {
            voltar_a(pasta, caminho)
        }
        Volta::BancoNovo => {
            let mut novo = Connection::open_in_memory()?;
            ensinar_funcoes(&novo)?;
            migration::atualizar(&mut novo, pasta)?;
            trocar_banco(pasta, &novo)
        }
    }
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

    fn limpar_miniaturas_soltas(
        &self,
        problemas: &[Problema],
    ) -> Result<Option<MiniaturasSalvas>, Erro> {
        let soltas: Vec<Impressao> = problemas
            .iter()
            .filter_map(|problema| match problema {
                Problema::MiniaturaSolta { impressao } => Some(*impressao),
                _ => None,
            })
            .collect();
        let salvas = self.salvar_miniaturas_sem_dono(&soltas)?;
        for impressao in soltas {
            self.conexao.execute(
                "DELETE FROM miniaturas.miniatura WHERE impressao = ?1
                 AND impressao NOT IN (SELECT impressao FROM conteudo)",
                [impressao],
            )?;
        }
        Ok(salvas)
    }

    fn tirar_sobras(
        &self,
        problemas: &[Problema],
        achados: &[Achado],
    ) -> Result<Vec<PathBuf>, Erro> {
        let mut sobras: Vec<&Path> = problemas
            .iter()
            .filter_map(|problema| match problema {
                Problema::EntradaAbandonada { caminho } => Some(caminho.as_path()),
                _ => None,
            })
            .collect();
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
