use std::fmt;
use std::io;
use std::path::PathBuf;

#[derive(Debug)]
pub enum Erro {
    Banco(rusqlite::Error),
    Arquivo { caminho: PathBuf, causa: io::Error },
    AppAntigo { biblioteca: u32, app: u32 },
    ItemInexistente,
}

impl Erro {
    pub(crate) fn arquivo(caminho: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Self {
        let caminho = caminho.into();
        move |causa| Self::Arquivo { caminho, causa }
    }
}

impl From<rusqlite::Error> for Erro {
    fn from(causa: rusqlite::Error) -> Self {
        Self::Banco(causa)
    }
}

impl fmt::Display for Erro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Banco(causa) => write!(f, "o banco da biblioteca falhou: {causa}"),
            Self::Arquivo { caminho, causa } => write!(f, "{}: {causa}", caminho.display()),
            Self::AppAntigo { biblioteca, app } => write!(
                f,
                "a biblioteca está na versão {biblioteca} e este app só conhece a {app}; atualize o app"
            ),
            Self::ItemInexistente => write!(f, "o item não existe na biblioteca"),
        }
    }
}

impl std::error::Error for Erro {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Banco(causa) => Some(causa),
            Self::Arquivo { causa, .. } => Some(causa),
            Self::AppAntigo { .. } | Self::ItemInexistente => None,
        }
    }
}
