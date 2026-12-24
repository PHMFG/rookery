use std::fmt;
use std::io;
use std::path::PathBuf;

const MEGA: u64 = 1024 * 1024;

#[derive(Debug)]
pub enum Error {
    Database(rusqlite::Error),
    File { path: PathBuf, cause: io::Error },
    AppTooOld { library: u32, app: u32 },
    OutdatedFormat { library: u32 },
    LibraryNotFound { path: PathBuf },
    LostDatabase { path: PathBuf },
    BackupInsideLibrary,
    UnreadableBackup { path: PathBuf },
    FolderNotEmpty { path: PathBuf },
    LibraryInUse,
    DiskFull { missing: u64 },
    MissingOriginal,
    ItemNotFound,
    FolderNotFound,
    TagNotFound,
    AnnotationNotFound,
    FolderInsideItself,
    EmptyName,
    EmptyAnnotation,
    ChangedSince,
    NothingToUndo,
    UnreadableQuery(serde_json::Error),
}

impl Error {
    pub(crate) fn file(path: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Self {
        let path = path.into();
        move |cause| Self::File { path, cause }
    }
}

impl From<rusqlite::Error> for Error {
    fn from(cause: rusqlite::Error) -> Self {
        Self::Database(cause)
    }
}

impl Error {
    pub fn what_happened(&self) -> String {
        match self {
            Self::Database(cause) => format!("o banco da biblioteca falhou: {cause}"),
            Self::File { path, cause } => {
                format!("não foi possível usar {}: {cause}", path.display())
            }
            Self::AppTooOld { library, app } => {
                format!("a biblioteca está na versão {library} e este app só conhece a {app}")
            }
            Self::OutdatedFormat { library } => {
                format!("a biblioteca ainda está na versão {library}")
            }
            Self::LibraryNotFound { path } => {
                format!("não há biblioteca em {}", path.display())
            }
            Self::LostDatabase { path } => {
                format!(
                    "falta o banco da biblioteca, {}, mas o resto dela está no lugar",
                    path.display()
                )
            }
            Self::BackupInsideLibrary => {
                "a cópia não pode ficar dentro da própria biblioteca".to_owned()
            }
            Self::UnreadableBackup { path } => {
                format!("{} não é uma cópia que dê para abrir", path.display())
            }
            Self::FolderNotEmpty { path } => {
                format!("a pasta {} já tem outros arquivos", path.display())
            }
            Self::LibraryInUse => "outro programa está usando a biblioteca".to_owned(),
            Self::DiskFull { missing } => {
                format!("faltam {} MB no disco", missing.div_ceil(MEGA))
            }
            Self::MissingOriginal => {
                "o arquivo saiu da biblioteca antes de ser registrado".to_owned()
            }
            Self::ItemNotFound => "o item não existe ou já está na lixeira".to_owned(),
            Self::FolderNotFound => "a pasta não existe na biblioteca".to_owned(),
            Self::TagNotFound => "a etiqueta não existe na biblioteca".to_owned(),
            Self::AnnotationNotFound => "a anotação não existe mais".to_owned(),
            Self::FolderInsideItself => "uma pasta não pode ficar dentro dela mesma".to_owned(),
            Self::EmptyName => "o nome está vazio".to_owned(),
            Self::EmptyAnnotation => "a anotação está vazia".to_owned(),
            Self::ChangedSince => {
                "algo mudou depois desta operação, então ela não pode ser desfeita".to_owned()
            }
            Self::NothingToUndo => "não há mais nada para desfazer ou refazer".to_owned(),
            Self::UnreadableQuery(cause) => {
                format!("a pesquisa salva não pôde ser lida: {cause}")
            }
        }
    }

    pub const fn next_step(&self) -> &'static str {
        match self {
            Self::Database(_) => "confira a biblioteca com `rookery check`",
            Self::File { .. } => "veja se o disco está ligado e se há permissão",
            Self::AppTooOld { .. } => "atualize o app",
            Self::OutdatedFormat { .. } => {
                "abra em um app atual ou use `rookery repair`, que guarda uma cópia antes"
            }
            Self::LibraryNotFound { .. } => "ligue o disco ou escolha a pasta nova",
            Self::LostDatabase { .. } => {
                "se a pasta ainda está sendo copiada ou sincronizada, espere terminar e confira se o banco chegou. Se ele não vier, feche os apps e use `rookery repair`, que volta à melhor cópia"
            }
            Self::BackupInsideLibrary => "escolha outra pasta",
            Self::UnreadableBackup { .. } => "escolha outra cópia",
            Self::FolderNotEmpty { .. } => "escolha uma pasta vazia",
            Self::LibraryInUse => "feche os apps e tente de novo",
            Self::DiskFull { .. } => "libere espaço e tente de novo",
            Self::MissingOriginal => "guarde o arquivo de novo",
            Self::ItemNotFound
            | Self::FolderNotFound
            | Self::TagNotFound
            | Self::AnnotationNotFound => "atualize a lista",
            Self::FolderInsideItself => "escolha outro lugar",
            Self::EmptyName | Self::EmptyAnnotation => "escreva pelo menos uma letra",
            Self::ChangedSince => "mude à mão o que quiser voltar",
            Self::NothingToUndo => "nada precisa ser feito",
            Self::UnreadableQuery(_) => "crie a pesquisa de novo",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}; {}", self.what_happened(), self.next_step())
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Database(cause) => Some(cause),
            Self::File { cause, .. } => Some(cause),
            Self::UnreadableQuery(cause) => Some(cause),
            _ => None,
        }
    }
}
