use std::fmt;
use std::io;
use std::path::PathBuf;

const MEGA: u64 = 1024 * 1024;

#[derive(Debug)]
pub enum Erro {
    Banco(rusqlite::Error),
    Arquivo { caminho: PathBuf, causa: io::Error },
    AppAntigo { biblioteca: u32, app: u32 },
    FormatoAntigo { biblioteca: u32 },
    BibliotecaNaoEncontrada { caminho: PathBuf },
    BancoPerdido { caminho: PathBuf },
    CopiaDentroDaBiblioteca,
    CopiaIlegivel { caminho: PathBuf },
    PastaOcupada { caminho: PathBuf },
    BibliotecaEmUso,
    DiscoCheio { faltam: u64 },
    OriginalSumiu,
    ItemInexistente,
    PastaInexistente,
    EtiquetaInexistente,
    AnotacaoInexistente,
    PastaDentroDela,
    NomeVazio,
    AnotacaoVazia,
    MudouDepois,
    NadaParaDesfazer,
    ConsultaIlegivel(serde_json::Error),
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

impl Erro {
    pub fn o_que_houve(&self) -> String {
        match self {
            Self::Banco(causa) => format!("o banco da biblioteca falhou: {causa}"),
            Self::Arquivo { caminho, causa } => {
                format!("não foi possível usar {}: {causa}", caminho.display())
            }
            Self::AppAntigo { biblioteca, app } => {
                format!("a biblioteca está na versão {biblioteca} e este app só conhece a {app}")
            }
            Self::FormatoAntigo { biblioteca } => {
                format!("a biblioteca ainda está na versão {biblioteca}")
            }
            Self::BibliotecaNaoEncontrada { caminho } => {
                format!("não há biblioteca em {}", caminho.display())
            }
            Self::BancoPerdido { caminho } => {
                format!(
                    "falta o banco da biblioteca, {}, mas o resto dela está no lugar",
                    caminho.display()
                )
            }
            Self::CopiaDentroDaBiblioteca => {
                "a cópia não pode ficar dentro da própria biblioteca".to_owned()
            }
            Self::CopiaIlegivel { caminho } => {
                format!("{} não é uma cópia que dê para abrir", caminho.display())
            }
            Self::PastaOcupada { caminho } => {
                format!("a pasta {} já tem outros arquivos", caminho.display())
            }
            Self::BibliotecaEmUso => "outro programa está usando a biblioteca".to_owned(),
            Self::DiscoCheio { faltam } => {
                format!("faltam {} MB no disco", faltam.div_ceil(MEGA))
            }
            Self::OriginalSumiu => {
                "o arquivo saiu da biblioteca antes de ser registrado".to_owned()
            }
            Self::ItemInexistente => "o item não existe ou já está na lixeira".to_owned(),
            Self::PastaInexistente => "a pasta não existe na biblioteca".to_owned(),
            Self::EtiquetaInexistente => "a etiqueta não existe na biblioteca".to_owned(),
            Self::AnotacaoInexistente => "a anotação não existe mais".to_owned(),
            Self::PastaDentroDela => "uma pasta não pode ficar dentro dela mesma".to_owned(),
            Self::NomeVazio => "o nome está vazio".to_owned(),
            Self::AnotacaoVazia => "a anotação está vazia".to_owned(),
            Self::MudouDepois => {
                "algo mudou depois desta operação, então ela não pode ser desfeita".to_owned()
            }
            Self::NadaParaDesfazer => "não há mais nada para desfazer ou refazer".to_owned(),
            Self::ConsultaIlegivel(causa) => {
                format!("a pesquisa salva não pôde ser lida: {causa}")
            }
        }
    }

    pub const fn proximo_passo(&self) -> &'static str {
        match self {
            Self::Banco(_) => "confira a biblioteca com `rookery check`",
            Self::Arquivo { .. } => "veja se o disco está ligado e se há permissão",
            Self::AppAntigo { .. } => "atualize o app",
            Self::FormatoAntigo { .. } => {
                "abra em um app atual ou use `rookery repair`, que guarda uma cópia antes"
            }
            Self::BibliotecaNaoEncontrada { .. } => "ligue o disco ou escolha a pasta nova",
            Self::BancoPerdido { .. } => {
                "se a pasta ainda está sendo copiada ou sincronizada, espere terminar e confira se o banco chegou. Se ele não vier, feche os apps e use `rookery repair`, que volta à melhor cópia"
            }
            Self::CopiaDentroDaBiblioteca => "escolha outra pasta",
            Self::CopiaIlegivel { .. } => "escolha outra cópia",
            Self::PastaOcupada { .. } => "escolha uma pasta vazia",
            Self::BibliotecaEmUso => "feche os apps e tente de novo",
            Self::DiscoCheio { .. } => "libere espaço e tente de novo",
            Self::OriginalSumiu => "guarde o arquivo de novo",
            Self::ItemInexistente
            | Self::PastaInexistente
            | Self::EtiquetaInexistente
            | Self::AnotacaoInexistente => "atualize a lista",
            Self::PastaDentroDela => "escolha outro lugar",
            Self::NomeVazio | Self::AnotacaoVazia => "escreva pelo menos uma letra",
            Self::MudouDepois => "mude à mão o que quiser voltar",
            Self::NadaParaDesfazer => "nada precisa ser feito",
            Self::ConsultaIlegivel(_) => "crie a pesquisa de novo",
        }
    }
}

impl fmt::Display for Erro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}; {}", self.o_que_houve(), self.proximo_passo())
    }
}

impl std::error::Error for Erro {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Banco(causa) => Some(causa),
            Self::Arquivo { causa, .. } => Some(causa),
            Self::ConsultaIlegivel(causa) => Some(causa),
            _ => None,
        }
    }
}
