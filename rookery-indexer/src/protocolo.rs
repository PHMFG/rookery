use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::{Falha, Identidade, Vetor};

pub(crate) const VERSAO: u32 = 1;
const MAIOR_MENSAGEM: u32 = 64 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Conteudo {
    Imagem(PathBuf),
    Texto {
        titulo: Option<String>,
        texto: String,
    },
    Documento {
        titulo: Option<String>,
        texto: String,
        arquivo: PathBuf,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Parte {
    Aparencia,
    Descricao,
}

impl Parte {
    pub const TODAS: [Self; 2] = [Self::Aparencia, Self::Descricao];

    #[cfg(feature = "programa")]
    pub const fn codigo(self) -> u8 {
        match self {
            Self::Aparencia => 0,
            Self::Descricao => 1,
        }
    }

    #[cfg(feature = "programa")]
    pub const fn do_codigo(codigo: u8) -> Self {
        match codigo {
            0 => Self::Aparencia,
            _ => Self::Descricao,
        }
    }
}

impl Conteudo {
    #[cfg(feature = "programa")]
    pub(crate) const fn parte(&self) -> Parte {
        match self {
            Self::Imagem(_) => Parte::Aparencia,
            Self::Texto { .. } | Self::Documento { .. } => Parte::Descricao,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Novo {
    pub item: Identidade,
    pub conteudo: Conteudo,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Onde {
    EmTudo,
    Entre(Vec<Identidade>),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Achado {
    pub item: Identidade,
    pub semelhanca: f32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Danificado {
    pub item: Identidade,
    pub motivo: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Situacao {
    pub prontos: usize,
    pub na_fila: usize,
    pub danificados: Vec<Danificado>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Pedido {
    Aquecer,
    LerFrase(String),
    LerConteudo(Conteudo),
    LerGuardado(Identidade),
    Pesquisar {
        frase: String,
        quantos: usize,
        onde: Onde,
    },
    Proximos {
        vetor: Vetor,
        quantos: usize,
        onde: Onde,
    },
    Indexar(Vec<Novo>),
    Esquecer(Vec<Identidade>),
    EsquecerDescricao(Vec<Identidade>),
    Faltam(Vec<Identidade>),
    Situacao,
    ConferirModelo,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Resposta {
    Feito,
    Vetor(Vetor),
    Guardado(Option<Vetor>),
    Achados(Vec<Achado>),
    Itens(Vec<Identidade>),
    Situacao(Situacao),
    Falha(Falha),
}

#[derive(Serialize, Deserialize)]
struct Envelope<T> {
    versao: u32,
    corpo: T,
}

#[derive(Deserialize)]
struct SoVersao {
    versao: u32,
}

pub(crate) enum Recebido<T> {
    Entendido(T),
    OutraVersao(u32),
}

pub(crate) struct Conversa {
    ligacao: UnixStream,
    fim: Instant,
}

impl Conversa {
    pub const fn nova(ligacao: UnixStream, fim: Instant) -> Self {
        Self { ligacao, fim }
    }

    #[cfg(feature = "programa")]
    pub const fn adiar(&mut self, fim: Instant) {
        self.fim = fim;
    }

    pub fn enviar(&mut self, corpo: &impl Serialize) -> io::Result<()> {
        self.enviar_na_versao(VERSAO, corpo)
    }

    fn enviar_na_versao(&mut self, versao: u32, corpo: &impl Serialize) -> io::Result<()> {
        let mut mensagem = vec![0; size_of::<u32>()];
        serde_json::to_writer(&mut mensagem, &Envelope { versao, corpo })?;
        let tamanho = u32::try_from(mensagem.len() - size_of::<u32>())
            .ok()
            .filter(|tamanho| *tamanho <= MAIOR_MENSAGEM)
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "a mensagem é grande demais"))?;
        mensagem[..size_of::<u32>()].copy_from_slice(&tamanho.to_le_bytes());
        self.write_all(&mensagem)
    }

    pub fn receber<T: DeserializeOwned>(&mut self) -> io::Result<Recebido<T>> {
        let mut tamanho = [0; size_of::<u32>()];
        self.read_exact(&mut tamanho)?;
        let tamanho = u32::from_le_bytes(tamanho);
        if tamanho > MAIOR_MENSAGEM {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "a mensagem é grande demais",
            ));
        }
        let mut mensagem = Vec::new();
        Read::by_ref(self)
            .take(u64::from(tamanho))
            .read_to_end(&mut mensagem)?;
        if mensagem.len() < tamanho as usize {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        let SoVersao { versao } = serde_json::from_slice(&mensagem)?;
        if versao != VERSAO {
            return Ok(Recebido::OutraVersao(versao));
        }
        let Envelope { corpo, .. } = serde_json::from_slice(&mensagem)?;
        Ok(Recebido::Entendido(corpo))
    }

    fn quanto_falta(&self) -> io::Result<Duration> {
        let falta = self.fim.saturating_duration_since(Instant::now());
        if falta.is_zero() {
            return Err(ErrorKind::TimedOut.into());
        }
        Ok(falta)
    }
}

impl Read for Conversa {
    fn read(&mut self, destino: &mut [u8]) -> io::Result<usize> {
        aceitar_fechada(self.ligacao.set_read_timeout(Some(self.quanto_falta()?)))?;
        self.ligacao.read(destino)
    }
}

impl Write for Conversa {
    fn write(&mut self, dados: &[u8]) -> io::Result<usize> {
        aceitar_fechada(self.ligacao.set_write_timeout(Some(self.quanto_falta()?)))?;
        self.ligacao.write(dados)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.ligacao.flush()
    }
}

fn aceitar_fechada(prazo: io::Result<()>) -> io::Result<()> {
    match prazo {
        Err(causa) if causa.kind() == ErrorKind::InvalidInput => Ok(()),
        prazo => prazo,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const PRAZO: Duration = Duration::from_secs(5);

    fn par(prazo: Duration) -> (Conversa, Conversa) {
        let (um, outro) = UnixStream::pair().expect("o sistema cria um par de ligações");
        let fim = Instant::now() + prazo;
        (Conversa::nova(um, fim), Conversa::nova(outro, fim))
    }

    #[test]
    fn mensagem_chega_igual_mesmo_se_quem_mandou_ja_fechou() {
        let (mut um, mut outro) = par(PRAZO);
        let pedido = Pedido::LerFrase("gatos no sofá".into());
        um.enviar(&pedido).unwrap();
        drop(um);
        let Recebido::Entendido(recebido) = outro.receber::<Pedido>().unwrap() else {
            unreachable!("as duas pontas usam a mesma versão");
        };
        assert_eq!(recebido, pedido);
    }

    #[test]
    fn versao_diferente_e_avisada_sem_ler_o_corpo() {
        let (mut um, mut outro) = par(PRAZO);
        um.enviar_na_versao(9, &"corpo que esta versão não conhece")
            .unwrap();
        assert!(matches!(
            outro.receber::<Pedido>().unwrap(),
            Recebido::OutraVersao(9)
        ));
    }

    #[test]
    fn tamanho_absurdo_e_recusado_sem_reservar_memoria() {
        let (mut um, mut outro) = par(PRAZO);
        um.write_all(&u32::MAX.to_le_bytes()).unwrap();
        let erro = outro.receber::<Pedido>().err().unwrap();
        assert_eq!(erro.kind(), ErrorKind::InvalidData);
    }

    #[test]
    fn silencio_acaba_no_prazo() {
        let (_um, mut outro) = par(Duration::from_millis(50));
        let erro = outro.receber::<Pedido>().err().unwrap();
        assert!(matches!(
            erro.kind(),
            ErrorKind::WouldBlock | ErrorKind::TimedOut
        ));
    }
}
