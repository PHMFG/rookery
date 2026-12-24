use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

use crate::aviso::tocar;
use crate::conexao::{
    Uso, abrir_para_gravar, agora, apagar_miniaturas, cabecalho_das_miniaturas_abre,
    caminho_do_banco, esta_danificado, marcar_uso, marcar_uso_na_vez, preparar_miniaturas,
    travar_abertura, usar_sozinho_na_vez,
};
use crate::cores::perceptual;
use crate::historico::Registro;
use crate::leitura::{Acao, Leitor, caminho_do_original, identidade};
use crate::organizacao::exigir;
use crate::preparo::{Preparado, empacotar, preparar, preparar_sem_gravar};
use crate::repetidos::gravar_assinatura;
use crate::{
    Autor, BibliotecaId, Efeito, Erro, Gesto, Impressao, ItemId, Porta, Situacao, Tipo, migracao,
    original,
};

const UM_DIA: i64 = 24 * 60 * 60 * 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guardado {
    Novo(ItemId),
    Repetido(ItemId),
}

impl Guardado {
    pub const fn item(self) -> ItemId {
        match self {
            Self::Novo(item) | Self::Repetido(item) => item,
        }
    }
}

pub struct Biblioteca {
    pub(crate) conexao: Connection,
    pub(crate) pasta: PathBuf,
    pub(crate) autor: Autor,
    pub(crate) efeito: Efeito,
    id: BibliotecaId,
    uso: Uso,
}

impl Biblioteca {
    pub fn abrir(pasta: impl Into<PathBuf>, autor: Autor) -> Result<Self, Erro> {
        let pasta = pasta.into();
        if caminho_do_banco(&pasta).is_file() {
            let se_for_antiga = if autor.porta == Porta::Manutencao {
                SeForAntiga::Recusar
            } else {
                SeForAntiga::Atualizar
            };
            Self::entrar(pasta, autor, se_for_antiga)
        } else {
            Err(Erro::BibliotecaNaoEncontrada { caminho: pasta })
        }
    }

    pub fn abrir_ou_criar(pasta: impl Into<PathBuf>, autor: Autor) -> Result<Self, Erro> {
        let pasta = pasta.into();
        fs::create_dir_all(&pasta).map_err(Erro::arquivo(&pasta))?;
        let tem_outros = tem_outros_arquivos(&pasta)?;
        if tem_outros && !caminho_do_banco(&pasta).is_file() {
            return Err(Erro::PastaOcupada { caminho: pasta });
        }
        Self::entrar(pasta, autor, SeForAntiga::Atualizar)
    }

    fn entrar(pasta: PathBuf, autor: Autor, se_for_antiga: SeForAntiga) -> Result<Self, Erro> {
        let _um_app_por_vez = travar_abertura(&pasta)?;
        if !cabecalho_das_miniaturas_abre(&pasta) && usar_sozinho_na_vez(&pasta).is_ok() {
            apagar_miniaturas(&pasta)?;
        }
        let uso = marcar_uso_na_vez(&pasta)?;
        Self::preparar_pasta(pasta, autor, uso, se_for_antiga)
    }

    pub(crate) fn preparar_pasta(
        pasta: PathBuf,
        autor: Autor,
        uso: Uso,
        se_for_antiga: SeForAntiga,
    ) -> Result<Self, Erro> {
        let mut conexao = abrir_para_gravar(&pasta)?;
        if migracao::sem_formato(&conexao)? && original::ha_algum(&pasta) {
            return Err(Erro::BancoPerdido {
                caminho: caminho_do_banco(&pasta),
            });
        }
        match se_for_antiga {
            SeForAntiga::Atualizar => migracao::atualizar(&mut conexao, &pasta)?,
            SeForAntiga::Recusar => {
                migracao::exigir_formato_atual(&conexao)?;
            }
        }
        preparar_miniaturas(&conexao)?;
        let id = identidade(&conexao)?;
        anotar_visita(&conexao, &autor)?;
        Ok(Self {
            conexao,
            pasta,
            autor,
            efeito: Efeito::default(),
            id,
            uso,
        })
    }

    pub const fn id(&self) -> BibliotecaId {
        self.id
    }

    pub fn pasta(&self) -> &Path {
        &self.pasta
    }

    pub fn leitor(&self) -> Result<Leitor, Erro> {
        Leitor::com_uso(&self.pasta, self.uso.clone())
    }

    pub fn preparar(pasta: &Path, origem: &Path) -> Result<Preparado, Erro> {
        let _uso = marcar_uso(pasta)?;
        preparar(pasta, origem)
    }

    pub fn guardar(&mut self, origem: &Path) -> Result<Guardado, Erro> {
        migracao::conferir(&self.conexao)?;
        let guardados = match self.efeito {
            Efeito::Simular => self.registrar([&preparar_sem_gravar(origem)?]),
            Efeito::Gravar => {
                let tentativa = self.registrar([&preparar(&self.pasta, origem)?]);
                if matches!(tentativa, Err(Erro::OriginalSumiu)) {
                    self.registrar([&preparar(&self.pasta, origem)?])
                } else {
                    tentativa
                }
            }
        };
        guardados?.pop().ok_or(Erro::ItemInexistente)
    }

    pub fn registrar<'a>(
        &mut self,
        preparados: impl IntoIterator<Item = &'a Preparado>,
    ) -> Result<Vec<Guardado>, Erro> {
        let (pasta, app) = (self.pasta.clone(), self.autor.app.clone());
        let preparados: Vec<&Preparado> = preparados.into_iter().collect();
        self.gravar_miniaturas(&preparados)?;
        self.operar(Gesto::Guardar, |registro| {
            preparados
                .into_iter()
                .map(|preparado| {
                    let conteudo = registrar_conteudo(registro, &pasta, preparado)?;
                    registrar_item(registro, preparado, &app).map(|item| match conteudo {
                        Conteudo::Novo => Guardado::Novo(item),
                        Conteudo::Repetido => Guardado::Repetido(item),
                    })
                })
                .collect()
        })
    }

    pub fn mandar_para_lixeira(&mut self, itens: &[ItemId]) -> Result<(), Erro> {
        self.operar(Gesto::MandarParaLixeira, |registro| {
            let mut troca = registro.transacao.prepare_cached(
                "UPDATE item SET lixeira_em = ?2 WHERE id = ?1 AND lixeira_em IS NULL",
            )?;
            for item in itens {
                exigir(troca.execute(params![item, registro.agora])?)?;
                registro.anotar(*item, Acao::FoiParaLixeira)?;
            }
            Ok(())
        })
    }

    pub fn trazer_da_lixeira(&mut self, itens: &[ItemId]) -> Result<(), Erro> {
        self.operar(Gesto::TrazerDaLixeira, |registro| {
            let mut troca = registro.transacao.prepare_cached(
                "UPDATE item SET lixeira_em = NULL WHERE id = ?1 AND lixeira_em IS NOT NULL",
            )?;
            for item in itens {
                exigir(troca.execute([item])?)?;
                registro.anotar(*item, Acao::Voltou)?;
            }
            Ok(())
        })
    }

    pub fn original(&self, item: ItemId) -> Result<PathBuf, Erro> {
        caminho_do_original(&self.conexao, &self.pasta, item)
    }

    pub(crate) fn gravar_miniaturas(&mut self, preparados: &[&Preparado]) -> Result<(), Erro> {
        if self.efeito == Efeito::Simular {
            return Ok(());
        }
        let prontas = preparados.iter().filter_map(|preparado| {
            let imagem = preparado.previa.miniatura()?;
            Some((preparado.impressao, imagem))
        });
        self.mexer_nas_miniaturas(|transacao| {
            let mut inserir = transacao.prepare_cached(
                "INSERT OR IGNORE INTO miniaturas.miniatura (impressao, dados) VALUES (?1, ?2)",
            )?;
            for (impressao, imagem) in prontas {
                inserir.execute(params![impressao, imagem.dados])?;
                gravar_assinatura(transacao, impressao, &imagem.assinatura)?;
            }
            Ok(())
        })
    }

    pub(crate) fn mexer_nas_miniaturas(
        &mut self,
        mexer: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<()>,
    ) -> Result<(), Erro> {
        let transacao = self
            .conexao
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        migracao::conferir(&transacao)?;
        match mexer(&transacao).and_then(|()| transacao.commit()) {
            Err(causa) if !esta_danificado(&causa) => Err(causa.into()),
            _ => Ok(()),
        }
    }

    pub(crate) fn avisar(&self) {
        if self.efeito == Efeito::Gravar {
            tocar(self.id);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SeForAntiga {
    Atualizar,
    Recusar,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Conteudo {
    Novo,
    Repetido,
}

pub(crate) fn registrar_conteudo(
    registro: &Registro<'_>,
    pasta: &Path,
    preparado: &Preparado,
) -> Result<Conteudo, Erro> {
    let imagem = preparado.previa.miniatura();
    let (largura, altura, cor) = imagem.map_or((0, 0, 0), |imagem| {
        (imagem.largura, imagem.altura, imagem.cor)
    });
    let linhas = registro
        .transacao
        .prepare_cached(
            "INSERT OR IGNORE INTO conteudo
                 (impressao, extensao, bytes, largura, altura, cor, tipo, situacao)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )?
        .execute(params![
            preparado.impressao,
            preparado.extensao,
            preparado.bytes,
            largura,
            altura,
            cor,
            preparado.tipo().codigo(),
            preparado.previa.situacao().codigo(),
        ])?;
    registro
        .transacao
        .prepare_cached("DELETE FROM a_apagar WHERE impressao = ?1")?
        .execute([preparado.impressao])?;
    if preparado.na_biblioteca {
        conferir_presenca(registro, pasta, preparado)?;
    }
    gravar_cores(registro.transacao, preparado)?;
    if linhas == 0 {
        reconhecer(registro, preparado)?;
        Ok(Conteudo::Repetido)
    } else {
        Ok(Conteudo::Novo)
    }
}

fn reconhecer(registro: &Registro<'_>, preparado: &Preparado) -> Result<(), Erro> {
    let (tipo, situacao) = registro
        .transacao
        .prepare_cached("SELECT tipo, situacao FROM conteudo WHERE impressao = ?1")?
        .query_row([preparado.impressao], |linha| {
            Ok((
                Tipo::do_codigo(linha.get(0)?),
                Situacao::do_codigo(linha.get(1)?),
            ))
        })?;
    if tipo == Tipo::Outro && preparado.tipo() != Tipo::Outro {
        registro.transacao.execute(
            "UPDATE conteudo SET tipo = ?2 WHERE impressao = ?1",
            params![preparado.impressao, preparado.tipo().codigo()],
        )?;
    }
    if preparado.na_biblioteca && matches!(situacao, Situacao::Sumiu | Situacao::Alterado) {
        marcar_como_reposto(registro, preparado)?;
    }
    Ok(())
}

pub(crate) fn marcar_como_reposto(
    registro: &Registro<'_>,
    preparado: &Preparado,
) -> Result<(), Erro> {
    registro.transacao.execute(
        "UPDATE conteudo SET situacao = ?2 WHERE impressao = ?1",
        params![preparado.impressao, preparado.previa.situacao().codigo()],
    )?;
    gravar_cores(registro.transacao, preparado)?;
    avisar_donos(registro, preparado.impressao, Acao::Trocou)
}

pub(crate) fn avisar_donos(
    registro: &Registro<'_>,
    impressao: Impressao,
    acao: Acao,
) -> Result<(), Erro> {
    let donos: Vec<ItemId> = registro
        .transacao
        .prepare_cached("SELECT id FROM item WHERE impressao = ?1")?
        .query_map([impressao], |linha| linha.get(0))?
        .collect::<Result<_, _>>()?;
    donos
        .into_iter()
        .try_for_each(|item| registro.anotar(item, acao))
}

pub(crate) fn gravar_cores(conexao: &Connection, preparado: &Preparado) -> Result<(), Erro> {
    let Some(imagem) = preparado.previa.miniatura() else {
        return Ok(());
    };
    let mut inserir = conexao.prepare_cached(
        "INSERT OR IGNORE INTO cor
             (impressao, posicao, cor, parte, luz, verde_vermelho, azul_amarelo)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?;
    for (posicao, tom) in imagem.tons.iter().enumerate() {
        let [luz, verde_vermelho, azul_amarelo] = perceptual(tom.cor);
        inserir.execute(params![
            preparado.impressao,
            posicao,
            empacotar(tom.cor),
            tom.parte,
            luz,
            verde_vermelho,
            azul_amarelo,
        ])?;
    }
    Ok(())
}

fn conferir_presenca(
    registro: &Registro<'_>,
    pasta: &Path,
    preparado: &Preparado,
) -> Result<(), Erro> {
    let extensao: String = registro
        .transacao
        .prepare_cached("SELECT extensao FROM conteudo WHERE impressao = ?1")?
        .query_row([preparado.impressao], |linha| linha.get(0))?;
    let registrado = original::caminho(pasta, preparado.impressao, &extensao);
    let presente = original::caminho(pasta, preparado.impressao, &preparado.extensao);
    if extensao == preparado.extensao || !presente.is_file() {
        return if registrado.is_file() {
            Ok(())
        } else {
            Err(Erro::OriginalSumiu)
        };
    }
    if !original::inteiro(&registrado, preparado.impressao, preparado.bytes) {
        registro.transacao.execute(
            "UPDATE conteudo SET extensao = ?2 WHERE impressao = ?1",
            params![preparado.impressao, preparado.extensao],
        )?;
    }
    Ok(())
}

fn registrar_item(
    registro: &Registro<'_>,
    preparado: &Preparado,
    app: &str,
) -> Result<ItemId, Erro> {
    let item = ItemId::novo();
    registro
        .transacao
        .prepare_cached(
            "INSERT INTO item (id, impressao, nome, origem, guardado_em)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )?
        .execute(params![
            item,
            preparado.impressao,
            preparado.nome,
            app,
            registro.agora
        ])?;
    registro.refazer_texto(item)?;
    registro.anotar(item, Acao::Guardou)?;
    Ok(item)
}

fn anotar_visita(conexao: &Connection, autor: &Autor) -> Result<(), Erro> {
    let agora = agora();
    let anterior: Option<(u32, i64)> = conexao
        .query_row(
            "SELECT formato, visto_em FROM app WHERE nome = ?1",
            [&autor.app],
            |linha| Ok((linha.get(0)?, linha.get(1)?)),
        )
        .optional()?;
    let formato = migracao::formato_conhecido();
    if anterior.is_some_and(|(antes, visto)| antes == formato && agora - visto < UM_DIA) {
        return Ok(());
    }
    conexao.execute(
        "INSERT INTO app (nome, formato, visto_em) VALUES (?1, ?2, ?3)
         ON CONFLICT (nome) DO UPDATE SET formato = excluded.formato, visto_em = excluded.visto_em",
        params![autor.app, formato, agora],
    )?;
    Ok(())
}

fn tem_outros_arquivos(pasta: &Path) -> Result<bool, Erro> {
    let entradas = fs::read_dir(pasta).map_err(Erro::arquivo(pasta))?;
    for entrada in entradas {
        let nome = entrada.map_err(Erro::arquivo(pasta))?.file_name();
        let nome = nome.to_string_lossy();
        if !nome.starts_with('.') && !nome.ends_with(".lock") {
            return Ok(true);
        }
    }
    Ok(false)
}
