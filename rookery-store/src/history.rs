use rusqlite::session::Session;
use rusqlite::{Connection, Transaction, TransactionBehavior, params};

use crate::author::{Autor, Porta};
use crate::connection::agora;
use crate::reader::Acao;
use crate::{Biblioteca, Erro, ItemId, migration};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Estado {
    Feita,
    Desfeita,
    Presa,
    Abandonada,
}

impl Estado {
    pub const fn codigo(self) -> u8 {
        match self {
            Self::Feita => 0,
            Self::Desfeita => 1,
            Self::Presa => 2,
            Self::Abandonada => 3,
        }
    }
}

const TABELAS_QUE_VOLTAM: [&str; 8] = [
    "item",
    "pasta",
    "etiqueta",
    "item_pasta",
    "item_etiqueta",
    "item_versao",
    "consulta_salva",
    "anotacao",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesto {
    Guardar,
    MandarParaLixeira,
    TrazerDaLixeira,
    Renomear,
    Anotar,
    Avaliar,
    TrocarConteudo,
    Etiquetar,
    TirarEtiqueta,
    RenomearEtiqueta,
    CriarPasta,
    MudarPasta,
    ApagarPasta,
    TrazerPasta,
    PorNaPasta,
    TirarDaPasta,
    SalvarConsulta,
    ApagarConsulta,
    Consertar,
    Juntar,
    CriarAnotacao,
    MudarAnotacao,
    ApagarAnotacao,
}

impl Gesto {
    const TODOS: [Self; 23] = [
        Self::Guardar,
        Self::MandarParaLixeira,
        Self::TrazerDaLixeira,
        Self::Renomear,
        Self::Anotar,
        Self::Avaliar,
        Self::TrocarConteudo,
        Self::Etiquetar,
        Self::TirarEtiqueta,
        Self::RenomearEtiqueta,
        Self::CriarPasta,
        Self::MudarPasta,
        Self::ApagarPasta,
        Self::TrazerPasta,
        Self::PorNaPasta,
        Self::TirarDaPasta,
        Self::SalvarConsulta,
        Self::ApagarConsulta,
        Self::Consertar,
        Self::Juntar,
        Self::CriarAnotacao,
        Self::MudarAnotacao,
        Self::ApagarAnotacao,
    ];

    pub(crate) const fn codigo(self) -> u8 {
        match self {
            Self::Guardar => 1,
            Self::MandarParaLixeira => 2,
            Self::TrazerDaLixeira => 3,
            Self::Renomear => 4,
            Self::Anotar => 5,
            Self::Avaliar => 6,
            Self::TrocarConteudo => 7,
            Self::Etiquetar => 8,
            Self::TirarEtiqueta => 9,
            Self::RenomearEtiqueta => 10,
            Self::CriarPasta => 11,
            Self::MudarPasta => 12,
            Self::ApagarPasta => 13,
            Self::TrazerPasta => 14,
            Self::PorNaPasta => 15,
            Self::TirarDaPasta => 16,
            Self::SalvarConsulta => 17,
            Self::ApagarConsulta => 18,
            Self::Consertar => 19,
            Self::Juntar => 20,
            Self::CriarAnotacao => 21,
            Self::MudarAnotacao => 22,
            Self::ApagarAnotacao => 23,
        }
    }

    pub(crate) fn do_codigo(codigo: u8) -> Option<Self> {
        Self::TODOS
            .into_iter()
            .find(|gesto| gesto.codigo() == codigo)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Efeito {
    #[default]
    Gravar,
    Simular,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Volta {
    PelasMudancas,
    PelaLixeira,
}

pub(crate) struct Registro<'a> {
    pub transacao: &'a Transaction<'a>,
    pub agora: i64,
    pub operacao: i64,
}

impl Registro<'_> {
    pub fn anotar(&self, item: ItemId, acao: Acao) -> Result<(), Erro> {
        self.transacao
            .prepare_cached(
                "INSERT INTO mudanca (item, acao, em, operacao) VALUES (?1, ?2, ?3, ?4)",
            )?
            .execute(params![item, acao.codigo(), self.agora, self.operacao])?;
        Ok(())
    }

    pub fn anotar_organizacao(&self) -> Result<(), Erro> {
        self.anotar(ItemId::dos_bytes([0; 16]), Acao::Organizou)
    }

    pub fn refazer_texto(&self, item: ItemId) -> Result<(), Erro> {
        refazer_texto(self.transacao, item)
    }
}

impl Biblioteca {
    pub fn com_efeito(mut self, efeito: Efeito) -> Self {
        self.efeito = efeito;
        self
    }

    pub(crate) fn operar<T>(
        &mut self,
        gesto: Gesto,
        fazer: impl FnOnce(&Registro<'_>) -> Result<T, Erro>,
    ) -> Result<T, Erro> {
        let volta = if gesto == Gesto::Guardar {
            Volta::PelaLixeira
        } else {
            Volta::PelasMudancas
        };
        let transacao = self
            .conexao
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        migration::conferir(&transacao)?;
        abandonar_desfeitas(&transacao, &self.autor)?;
        let agora = agora();
        let operacao = abrir_operacao(&transacao, &self.autor, gesto, agora)?;
        let registro = Registro {
            transacao: &transacao,
            agora,
            operacao,
        };
        let resposta = match volta {
            Volta::PelaLixeira => fazer(&registro)?,
            Volta::PelasMudancas => {
                let (resposta, mudancas) = observar(&transacao, || fazer(&registro))?;
                transacao.execute(
                    "UPDATE operacao SET mudancas = ?2 WHERE numero = ?1",
                    params![operacao, mudancas],
                )?;
                resposta
            }
        };
        self.efeito.concluir(transacao)?;
        self.avisar();
        Ok(resposta)
    }
}

impl Efeito {
    pub(crate) fn concluir(self, transacao: Transaction<'_>) -> Result<(), Erro> {
        match self {
            Self::Gravar => transacao.commit()?,
            Self::Simular => transacao.rollback()?,
        }
        Ok(())
    }
}

fn abandonar_desfeitas(transacao: &Transaction<'_>, autor: &Autor) -> Result<(), Erro> {
    transacao
        .prepare_cached("UPDATE operacao SET desfeita = ?2 WHERE app = ?1 AND desfeita = 1")?
        .execute(params![autor.app, Estado::Abandonada.codigo()])?;
    Ok(())
}

fn abrir_operacao(
    transacao: &Transaction<'_>,
    autor: &Autor,
    gesto: Gesto,
    agora: i64,
) -> Result<i64, Erro> {
    transacao
        .prepare_cached("INSERT INTO operacao (app, porta, gesto, em) VALUES (?1, ?2, ?3, ?4)")?
        .execute(params![
            autor.app,
            Porta::codigo(autor.porta),
            gesto.codigo(),
            agora
        ])?;
    Ok(transacao.last_insert_rowid())
}

fn observar<T>(
    conexao: &Connection,
    fazer: impl FnOnce() -> Result<T, Erro>,
) -> Result<(T, Vec<u8>), Erro> {
    let mut sessao = Session::new(conexao)?;
    for tabela in TABELAS_QUE_VOLTAM {
        sessao.attach(Some(tabela))?;
    }
    let resposta = fazer()?;
    let mut mudancas = Vec::new();
    sessao.changeset_strm(&mut mudancas)?;
    Ok((resposta, mudancas))
}

pub(crate) const TEXTO_DO_ITEM: &str = "simplificar(
    nome || char(10) || nota || char(10) || ifnull(
        (SELECT group_concat(etiqueta.nome, char(10) ORDER BY etiqueta.chave)
         FROM item_etiqueta JOIN etiqueta ON etiqueta.id = item_etiqueta.etiqueta
         WHERE item_etiqueta.item = item.ordem), ''))";

pub(crate) fn refazer_texto(conexao: &Connection, item: ItemId) -> Result<(), Erro> {
    conexao
        .prepare_cached(&format!(
            "INSERT INTO texto (item, conteudo)
             SELECT ordem, {TEXTO_DO_ITEM} FROM item WHERE id = ?1
             ON CONFLICT (item) DO UPDATE SET conteudo = excluded.conteudo
             WHERE conteudo <> excluded.conteudo"
        ))?
        .execute([item])?;
    Ok(())
}
