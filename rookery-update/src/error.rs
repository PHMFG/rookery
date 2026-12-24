use std::fmt;
use std::io::{self, ErrorKind};
use std::path::PathBuf;

use semver::Version;

#[derive(Debug)]
pub enum Error {
    InvalidUrl(String),
    InvalidVersion(String),
    InvalidKey,
    NotInsideApp,
    TempFolder,
    AppMoved,
    AlreadyRunning,
    Canceled,
    NoResponse(String),
    Rejected {
        code: u16,
    },
    ResponseTooLarge {
        limit: u64,
    },
    UnreadableManifest(String),
    InvalidSignature,
    VersionMismatch {
        expected: Version,
        received: Version,
    },
    DownloadCutShort {
        received: u64,
        expected: u64,
    },
    TamperedPackage,
    InvalidPackage(String),
    DifferentApp {
        expected: String,
        received: String,
    },
    DifferentDeveloper(String),
    BrokenSeal(String),
    DiskWithoutSwap,
    DidNotReopen(Box<Error>),
    Program {
        name: &'static str,
        cause: String,
    },
    File {
        path: PathBuf,
        cause: io::Error,
    },
}

impl Error {
    pub(crate) fn file(path: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Self {
        let path = path.into();
        move |cause| Self::File { path, cause }
    }

    pub fn next_step(&self) -> &'static str {
        match self {
            Self::InvalidUrl(_) | Self::InvalidVersion(_) | Self::InvalidKey => {
                "Baixe o app de novo na página dele."
            }
            Self::NotInsideApp => "Abra o app pelo ícone e tente de novo.",
            Self::TempFolder => "Feche o app, arraste-o para a pasta Aplicativos e abra de novo.",
            Self::AppMoved | Self::DidNotReopen(_) => "Feche o app e abra de novo.",
            Self::AlreadyRunning => "Espere a outra janela terminar.",
            Self::Canceled => "Nada mudou. Atualize quando quiser.",
            Self::NoResponse(_) | Self::DownloadCutShort { .. } => {
                "Nada mudou. Confira a internet e tente de novo."
            }
            Self::Rejected { .. }
            | Self::ResponseTooLarge { .. }
            | Self::UnreadableManifest(_)
            | Self::Program { .. } => "Nada mudou. Tente de novo mais tarde.",
            Self::InvalidSignature
            | Self::VersionMismatch { .. }
            | Self::TamperedPackage
            | Self::InvalidPackage(_)
            | Self::DifferentApp { .. }
            | Self::DifferentDeveloper(_)
            | Self::BrokenSeal(_) => {
                "Nada mudou, e o arquivo não foi instalado. Tente de novo mais tarde e, se continuar, avise quem faz o app."
            }
            Self::DiskWithoutSwap => {
                "Mova o app para a pasta Aplicativos deste Mac e tente de novo."
            }
            Self::File { cause, .. } => disk_next_step(cause.kind()),
        }
    }
}

fn disk_next_step(kind: ErrorKind) -> &'static str {
    match kind {
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
            "Mova o app para uma pasta que você possa mudar, ou peça a quem administra este Mac."
        }
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => {
            "Libere espaço no disco e tente de novo."
        }
        _ => "Tente de novo. Se continuar, reinicie o Mac.",
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUrl(text) => {
                write!(f, "o endereço de atualização não serve: {text}")
            }
            Self::InvalidVersion(text) => {
                write!(f, "a versão não está no formato 1.2.3: {text}")
            }
            Self::InvalidKey => write!(f, "a chave pública de atualização não serve"),
            Self::NotInsideApp => write!(f, "este programa não está dentro de um .app"),
            Self::TempFolder => write!(
                f,
                "o macOS abriu o app em uma pasta provisória, onde ele não pode ser trocado"
            ),
            Self::AppMoved => write!(f, "o app mudou de lugar depois de aberto"),
            Self::AlreadyRunning => write!(f, "já existe uma atualização em andamento"),
            Self::Canceled => write!(f, "a atualização foi cancelada"),
            Self::NoResponse(cause) => {
                write!(f, "o servidor de atualização não respondeu: {cause}")
            }
            Self::Rejected { code } => {
                write!(f, "o servidor de atualização respondeu com o erro {code}")
            }
            Self::ResponseTooLarge { limit } => {
                write!(f, "o servidor mandou mais que os {limit} bytes esperados")
            }
            Self::UnreadableManifest(cause) => {
                write!(f, "não foi possível ler o que o servidor publicou: {cause}")
            }
            Self::InvalidSignature => {
                write!(f, "a assinatura da versão nova não é de quem faz o app")
            }
            Self::VersionMismatch { expected, received } => {
                write!(f, "a versão anunciada é {expected}, mas veio a {received}")
            }
            Self::DownloadCutShort { received, expected } => write!(
                f,
                "o download parou no meio: {received} de {expected} bytes"
            ),
            Self::TamperedPackage => {
                write!(f, "o arquivo baixado não é o que foi publicado")
            }
            Self::InvalidPackage(cause) => {
                write!(f, "o arquivo baixado não tem um app inteiro: {cause}")
            }
            Self::DifferentApp { expected, received } => {
                write!(f, "o arquivo é de outro app: {received}, e não {expected}")
            }
            Self::DifferentDeveloper(team) => write!(
                f,
                "a versão nova não foi assinada pela mesma equipe da atual ({team})"
            ),
            Self::BrokenSeal(cause) => {
                write!(f, "o macOS não abriria a versão nova: {cause}")
            }
            Self::DiskWithoutSwap => write!(
                f,
                "o disco onde o app está não permite trocar a versão com segurança"
            ),
            Self::DidNotReopen(cause) => write!(
                f,
                "a versão nova já está instalada, mas o app não conseguiu reabrir sozinho: {cause}"
            ),
            Self::Program { name, cause } => write!(f, "o {name} do macOS falhou: {cause}"),
            Self::File { path, cause } => write!(f, "{}: {cause}", path.display()),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::File { cause, .. } => Some(cause),
            Self::DidNotReopen(cause) => Some(cause),
            _ => None,
        }
    }
}
