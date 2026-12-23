use std::fmt;
use std::io::{self, ErrorKind};
use std::path::PathBuf;

use semver::Version;

#[derive(Debug)]
pub enum Erro {
    EnderecoInvalido(String),
    VersaoInvalida(String),
    ChaveInvalida,
    ForaDeUmApp,
    PastaProvisoria,
    AppMudouDeLugar,
    EmAndamento,
    Cancelada,
    SemResposta(String),
    Recusado {
        codigo: u16,
    },
    RespostaGrande {
        limite: u64,
    },
    AnuncioIlegivel(String),
    AssinaturaInvalida,
    VersaoDiferente {
        esperada: Version,
        recebida: Version,
    },
    DownloadCortado {
        recebidos: u64,
        esperados: u64,
    },
    PacoteAdulterado,
    PacoteInvalido(String),
    OutroApp {
        esperado: String,
        recebido: String,
    },
    OutroDesenvolvedor(String),
    SeloQuebrado(String),
    DiscoSemTroca,
    NaoReabriu(Box<Erro>),
    Programa {
        nome: &'static str,
        causa: String,
    },
    Arquivo {
        caminho: PathBuf,
        causa: io::Error,
    },
}

impl Erro {
    pub(crate) fn arquivo(caminho: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Self {
        let caminho = caminho.into();
        move |causa| Self::Arquivo { caminho, causa }
    }

    pub fn o_que_fazer(&self) -> &'static str {
        match self {
            Self::EnderecoInvalido(_) | Self::VersaoInvalida(_) | Self::ChaveInvalida => {
                "Baixe o app de novo na página dele."
            }
            Self::ForaDeUmApp => "Abra o app pelo ícone e tente de novo.",
            Self::PastaProvisoria => {
                "Feche o app, arraste-o para a pasta Aplicativos e abra de novo."
            }
            Self::AppMudouDeLugar | Self::NaoReabriu(_) => "Feche o app e abra de novo.",
            Self::EmAndamento => "Espere a outra janela terminar.",
            Self::Cancelada => "Nada mudou. Atualize quando quiser.",
            Self::SemResposta(_) | Self::DownloadCortado { .. } => {
                "Nada mudou. Confira a internet e tente de novo."
            }
            Self::Recusado { .. }
            | Self::RespostaGrande { .. }
            | Self::AnuncioIlegivel(_)
            | Self::Programa { .. } => "Nada mudou. Tente de novo mais tarde.",
            Self::AssinaturaInvalida
            | Self::VersaoDiferente { .. }
            | Self::PacoteAdulterado
            | Self::PacoteInvalido(_)
            | Self::OutroApp { .. }
            | Self::OutroDesenvolvedor(_)
            | Self::SeloQuebrado(_) => {
                "Nada mudou, e o arquivo não foi instalado. Tente de novo mais tarde e, se continuar, avise quem faz o app."
            }
            Self::DiscoSemTroca => "Mova o app para a pasta Aplicativos deste Mac e tente de novo.",
            Self::Arquivo { causa, .. } => saida_do_disco(causa.kind()),
        }
    }
}

fn saida_do_disco(motivo: ErrorKind) -> &'static str {
    match motivo {
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
            "Mova o app para uma pasta que você possa mudar, ou peça a quem administra este Mac."
        }
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => {
            "Libere espaço no disco e tente de novo."
        }
        _ => "Tente de novo. Se continuar, reinicie o Mac.",
    }
}

impl fmt::Display for Erro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EnderecoInvalido(texto) => {
                write!(f, "o endereço de atualização não serve: {texto}")
            }
            Self::VersaoInvalida(texto) => {
                write!(f, "a versão não está no formato 1.2.3: {texto}")
            }
            Self::ChaveInvalida => write!(f, "a chave pública de atualização não serve"),
            Self::ForaDeUmApp => write!(f, "este programa não está dentro de um .app"),
            Self::PastaProvisoria => write!(
                f,
                "o macOS abriu o app em uma pasta provisória, onde ele não pode ser trocado"
            ),
            Self::AppMudouDeLugar => write!(f, "o app mudou de lugar depois de aberto"),
            Self::EmAndamento => write!(f, "já existe uma atualização em andamento"),
            Self::Cancelada => write!(f, "a atualização foi cancelada"),
            Self::SemResposta(causa) => {
                write!(f, "o servidor de atualização não respondeu: {causa}")
            }
            Self::Recusado { codigo } => {
                write!(f, "o servidor de atualização respondeu com o erro {codigo}")
            }
            Self::RespostaGrande { limite } => {
                write!(f, "o servidor mandou mais que os {limite} bytes esperados")
            }
            Self::AnuncioIlegivel(causa) => {
                write!(f, "não foi possível ler o que o servidor publicou: {causa}")
            }
            Self::AssinaturaInvalida => {
                write!(f, "a assinatura da versão nova não é de quem faz o app")
            }
            Self::VersaoDiferente { esperada, recebida } => {
                write!(f, "a versão anunciada é {esperada}, mas veio a {recebida}")
            }
            Self::DownloadCortado {
                recebidos,
                esperados,
            } => write!(
                f,
                "o download parou no meio: {recebidos} de {esperados} bytes"
            ),
            Self::PacoteAdulterado => {
                write!(f, "o arquivo baixado não é o que foi publicado")
            }
            Self::PacoteInvalido(causa) => {
                write!(f, "o arquivo baixado não tem um app inteiro: {causa}")
            }
            Self::OutroApp { esperado, recebido } => {
                write!(f, "o arquivo é de outro app: {recebido}, e não {esperado}")
            }
            Self::OutroDesenvolvedor(equipe) => write!(
                f,
                "a versão nova não foi assinada pela mesma equipe da atual ({equipe})"
            ),
            Self::SeloQuebrado(causa) => {
                write!(f, "o macOS não abriria a versão nova: {causa}")
            }
            Self::DiscoSemTroca => write!(
                f,
                "o disco onde o app está não permite trocar a versão com segurança"
            ),
            Self::NaoReabriu(causa) => write!(
                f,
                "a versão nova já está instalada, mas o app não conseguiu reabrir sozinho: {causa}"
            ),
            Self::Programa { nome, causa } => write!(f, "o {nome} do macOS falhou: {causa}"),
            Self::Arquivo { caminho, causa } => write!(f, "{}: {causa}", caminho.display()),
        }
    }
}

impl std::error::Error for Erro {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Arquivo { causa, .. } => Some(causa),
            Self::NaoReabriu(causa) => Some(causa),
            _ => None,
        }
    }
}
