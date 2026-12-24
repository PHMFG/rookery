use rookery_store::Error;
use serde_json::{Value, json};

const FORMATO: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codigo {
    Certo,
    ProblemasEncontrados,
    UsoErrado,
    BibliotecaNaoEncontrada,
    BibliotecaEmUso,
    AppAntigo,
    DiscoCheio,
    Arquivo,
    Banco,
    NaoExiste,
    Conflito,
}

impl Codigo {
    pub const TODOS: [Self; 11] = [
        Self::Certo,
        Self::ProblemasEncontrados,
        Self::UsoErrado,
        Self::BibliotecaNaoEncontrada,
        Self::BibliotecaEmUso,
        Self::AppAntigo,
        Self::DiscoCheio,
        Self::Arquivo,
        Self::Banco,
        Self::NaoExiste,
        Self::Conflito,
    ];

    pub const fn numero(self) -> u8 {
        match self {
            Self::Certo => 0,
            Self::ProblemasEncontrados => 1,
            Self::UsoErrado => 2,
            Self::BibliotecaNaoEncontrada => 3,
            Self::BibliotecaEmUso => 4,
            Self::AppAntigo => 5,
            Self::DiscoCheio => 6,
            Self::Arquivo => 7,
            Self::Banco => 8,
            Self::NaoExiste => 9,
            Self::Conflito => 10,
        }
    }

    pub const fn nome(self) -> &'static str {
        match self {
            Self::Certo => "ok",
            Self::ProblemasEncontrados => "problems_found",
            Self::UsoErrado => "usage",
            Self::BibliotecaNaoEncontrada => "library_not_found",
            Self::BibliotecaEmUso => "library_in_use",
            Self::AppAntigo => "app_too_old",
            Self::DiscoCheio => "disk_full",
            Self::Arquivo => "file",
            Self::Banco => "database",
            Self::NaoExiste => "not_found",
            Self::Conflito => "conflict",
        }
    }

    pub const fn quando(self) -> &'static str {
        match self {
            Self::Certo => "Deu certo",
            Self::ProblemasEncontrados => "A conferência achou problemas",
            Self::UsoErrado => "Comando ou opção que não existe",
            Self::BibliotecaNaoEncontrada => "Não há biblioteca nesse lugar",
            Self::BibliotecaEmUso => "Outro programa está usando a biblioteca",
            Self::AppAntigo => "A biblioteca é mais nova que este programa",
            Self::DiscoCheio => "Falta espaço no disco",
            Self::Arquivo => "Um arquivo ou pasta não pôde ser usado",
            Self::Banco => "O banco da biblioteca falhou",
            Self::NaoExiste => "O que foi pedido não existe",
            Self::Conflito => "O pedido não combina com o que já está lá",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Resposta {
    pub dados: Value,
    pub texto: String,
    pub codigo: Codigo,
}

impl Resposta {
    pub fn certa(dados: Value, texto: impl Into<String>) -> Self {
        Self {
            dados,
            texto: texto.into(),
            codigo: Codigo::Certo,
        }
    }

    pub fn com_codigo(self, codigo: Codigo) -> Self {
        Self { codigo, ..self }
    }

    pub(crate) fn em_json(&self, comando: &str) -> Value {
        json!({
            "format": FORMATO,
            "ok": self.codigo == Codigo::Certo,
            "command": comando,
            "code": self.codigo.nome(),
            "data": self.dados,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Falha {
    pub codigo: Codigo,
    pub mensagem: String,
    pub proximo: String,
}

impl Falha {
    pub fn nova(codigo: Codigo, mensagem: impl Into<String>, proximo: impl Into<String>) -> Self {
        Self {
            codigo,
            mensagem: mensagem.into(),
            proximo: proximo.into(),
        }
    }

    pub(crate) fn em_json(&self, comando: &str) -> Value {
        json!({
            "format": FORMATO,
            "ok": false,
            "command": comando,
            "code": self.codigo.nome(),
            "error": { "message": self.mensagem, "next": self.proximo },
        })
    }
}

impl From<Error> for Falha {
    fn from(erro: Error) -> Self {
        let codigo = match erro {
            Error::Database(_) | Error::LostDatabase { .. } | Error::UnreadableQuery(_) => {
                Codigo::Banco
            }
            Error::File { .. } | Error::MissingOriginal | Error::UnreadableBackup { .. } => {
                Codigo::Arquivo
            }
            Error::AppTooOld { .. } | Error::OutdatedFormat { .. } => Codigo::AppAntigo,
            Error::LibraryNotFound { .. } => Codigo::BibliotecaNaoEncontrada,
            Error::LibraryInUse => Codigo::BibliotecaEmUso,
            Error::DiskFull { .. } => Codigo::DiscoCheio,
            Error::ItemNotFound
            | Error::FolderNotFound
            | Error::TagNotFound
            | Error::AnnotationNotFound => Codigo::NaoExiste,
            Error::EmptyName | Error::EmptyAnnotation => Codigo::UsoErrado,
            Error::FolderNotEmpty { .. }
            | Error::BackupInsideLibrary
            | Error::FolderInsideItself
            | Error::ChangedSince
            | Error::NothingToUndo => Codigo::Conflito,
        };
        Self::nova(codigo, erro.what_happened(), erro.next_step())
    }
}

#[cfg(test)]
mod testes {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn cada_erro_tem_numero_e_nome_proprios() {
        let numeros: HashSet<u8> = Codigo::TODOS.map(Codigo::numero).into();
        let nomes: HashSet<&str> = Codigo::TODOS.map(Codigo::nome).into();
        assert_eq!((numeros.len(), nomes.len()), (11, 11));
    }

    #[test]
    fn toda_falha_diz_o_proximo_passo() {
        let falha = Falha::from(Error::LibraryInUse);
        assert_eq!(falha.codigo, Codigo::BibliotecaEmUso);
        assert!(!falha.proximo.is_empty());
    }
}
