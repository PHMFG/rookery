use std::io::{ErrorKind, Read};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::protocolo::{Conversa, Pedido, Recebido, Resposta, VERSAO};
use crate::{
    Achado, Conteudo, Erro, Falha, Identidade, NAO_ABRIU, Novo, Onde, Situacao, Vetor, endereco,
};

const NOME_DO_PROGRAMA: &str = "rookery-indexer";
const DESCANSO: Duration = Duration::from_secs(120);
const PRAZO: Duration = Duration::from_secs(30);
const ENTRE_TENTATIVAS: Duration = Duration::from_millis(5);
const MAIS_QUEDAS: usize = 4;
const MAIS_PARTIDAS: usize = 5;
const ITENS_POR_PEDIDO: usize = 500;
const BYTES_POR_PEDIDO: usize = 4 * 1024 * 1024;

pub struct Cliente {
    biblioteca: PathBuf,
    modelo: PathBuf,
    programa: PathBuf,
    descanso: Duration,
    prazo: Duration,
    aberto: Mutex<Option<Child>>,
}

#[derive(PartialEq, Eq)]
enum Partida {
    Tranquila,
    DepoisDeCair,
}

enum Tropeco {
    Fechado,
    Caiu,
    Definitivo(Erro),
}

impl Cliente {
    pub fn novo(biblioteca: impl Into<PathBuf>, modelo: impl Into<PathBuf>) -> Self {
        Self {
            biblioteca: biblioteca.into(),
            modelo: modelo.into(),
            programa: ao_lado_deste_programa(),
            descanso: DESCANSO,
            prazo: PRAZO,
            aberto: Mutex::default(),
        }
    }

    #[must_use]
    pub fn com_programa(mut self, programa: impl Into<PathBuf>) -> Self {
        self.programa = programa.into();
        self
    }

    #[must_use]
    pub const fn com_descanso(mut self, descanso: Duration) -> Self {
        self.descanso = descanso;
        self
    }

    #[must_use]
    pub const fn com_prazo(mut self, prazo: Duration) -> Self {
        self.prazo = prazo;
        self
    }

    pub fn aquecer(&self) -> Result<(), Erro> {
        self.fazer(&Pedido::Aquecer)
    }

    pub fn vetor_da_frase(&self, frase: &str) -> Result<Vetor, Erro> {
        self.vetor(&Pedido::LerFrase(frase.to_owned()))
    }

    pub fn vetor_do_conteudo(&self, conteudo: Conteudo) -> Result<Vetor, Erro> {
        self.vetor(&Pedido::LerConteudo(conteudo))
    }

    pub fn vetor_guardado(&self, item: Identidade) -> Result<Option<Vetor>, Erro> {
        match self.pedir(&Pedido::LerGuardado(item))? {
            Resposta::Guardado(vetor) => Ok(vetor),
            _ => Err(resposta_trocada()),
        }
    }

    pub fn pesquisar(&self, frase: &str, quantos: usize, onde: Onde) -> Result<Vec<Achado>, Erro> {
        self.achados(&Pedido::Pesquisar {
            frase: frase.to_owned(),
            quantos,
            onde,
        })
    }

    pub fn proximos(&self, vetor: Vetor, quantos: usize, onde: Onde) -> Result<Vec<Achado>, Erro> {
        self.achados(&Pedido::Proximos {
            vetor,
            quantos,
            onde,
        })
    }

    pub fn indexar(&self, novos: &[Novo]) -> Result<(), Erro> {
        em_partes(novos)
            .into_iter()
            .try_for_each(|parte| self.fazer(&Pedido::Indexar(parte.to_vec())))
    }

    pub fn esquecer(&self, itens: &[Identidade]) -> Result<(), Erro> {
        self.fazer(&Pedido::Esquecer(itens.to_vec()))
    }

    pub fn esquecer_descricao(&self, itens: &[Identidade]) -> Result<(), Erro> {
        self.fazer(&Pedido::EsquecerDescricao(itens.to_vec()))
    }

    pub fn faltam(&self, itens: &[Identidade]) -> Result<Vec<Identidade>, Erro> {
        match self.pedir(&Pedido::Faltam(itens.to_vec()))? {
            Resposta::Itens(itens) => Ok(itens),
            _ => Err(resposta_trocada()),
        }
    }

    pub fn situacao(&self) -> Result<Situacao, Erro> {
        match self.pedir(&Pedido::Situacao)? {
            Resposta::Situacao(situacao) => Ok(situacao),
            _ => Err(resposta_trocada()),
        }
    }

    pub fn conferir_modelo(&self) -> Result<(), Erro> {
        self.fazer(&Pedido::ConferirModelo)
    }

    fn fazer(&self, pedido: &Pedido) -> Result<(), Erro> {
        match self.pedir(pedido)? {
            Resposta::Feito => Ok(()),
            _ => Err(resposta_trocada()),
        }
    }

    fn vetor(&self, pedido: &Pedido) -> Result<Vetor, Erro> {
        match self.pedir(pedido)? {
            Resposta::Vetor(vetor) => Ok(vetor),
            _ => Err(resposta_trocada()),
        }
    }

    fn achados(&self, pedido: &Pedido) -> Result<Vec<Achado>, Erro> {
        match self.pedir(pedido)? {
            Resposta::Achados(achados) => Ok(achados),
            _ => Err(resposta_trocada()),
        }
    }

    fn pedir(&self, pedido: &Pedido) -> Result<Resposta, Erro> {
        let fim = Instant::now() + self.prazo;
        let mut quedas = 0;
        let mut partidas = 0;
        loop {
            match self.tentar(pedido, fim) {
                Ok(Resposta::Falha(Falha::Versao { programa })) if programa < VERSAO => {}
                Ok(Resposta::Falha(falha)) => return Err(Erro::Programa(falha)),
                Ok(resposta) => return Ok(resposta),
                Err(Tropeco::Definitivo(erro)) => return Err(erro),
                Err(Tropeco::Fechado) if partidas < MAIS_PARTIDAS => {
                    if self.ligar()? == Partida::DepoisDeCair {
                        partidas += 1;
                    }
                }
                Err(Tropeco::Fechado) => {
                    return Err(Erro::Parou("ele não consegue ficar aberto".into()));
                }
                Err(Tropeco::Caiu) if quedas < MAIS_QUEDAS => quedas += 1,
                Err(Tropeco::Caiu) => {
                    return Err(Erro::Parou("ele cai sempre que recebe este pedido".into()));
                }
            }
            if Instant::now() >= fim {
                return Err(Erro::Prazo);
            }
            thread::sleep(ENTRE_TENTATIVAS);
        }
    }

    fn tentar(&self, pedido: &Pedido, fim: Instant) -> Result<Resposta, Tropeco> {
        let ligacao = endereco::possiveis(&self.biblioteca)
            .map_err(|causa| Tropeco::Definitivo(Erro::arquivo(&self.biblioteca)(causa)))?
            .into_iter()
            .find_map(|endereco| UnixStream::connect(endereco).ok())
            .ok_or(Tropeco::Fechado)?;
        let mut conversa = Conversa::nova(ligacao, fim);
        conversa.enviar(pedido)?;
        match conversa.receber()? {
            Recebido::Entendido(resposta) => Ok(resposta),
            Recebido::OutraVersao(programa) => Ok(Resposta::Falha(Falha::Versao { programa })),
        }
    }

    fn ligar(&self) -> Result<Partida, Erro> {
        let mut aberto = self.aberto.lock().unwrap_or_else(PoisonError::into_inner);
        let mut partida = Partida::Tranquila;
        if let Some(filho) = aberto.as_mut() {
            match filho.try_wait().map_err(Erro::arquivo(&self.programa))? {
                None => return Ok(partida),
                Some(saida) if saida.code() == Some(NAO_ABRIU.into()) => {
                    let motivo = ultimas_palavras(filho);
                    *aberto = None;
                    return Err(Erro::Parou(motivo));
                }
                Some(saida) if !saida.success() => partida = Partida::DepoisDeCair,
                Some(_) => {}
            }
        }
        let filho = Command::new(&self.programa)
            .arg(&self.biblioteca)
            .arg(&self.modelo)
            .arg(self.descanso.as_millis().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()
            .map_err(Erro::arquivo(&self.programa))?;
        *aberto = Some(filho);
        Ok(partida)
    }
}

impl From<std::io::Error> for Tropeco {
    fn from(causa: std::io::Error) -> Self {
        match causa.kind() {
            ErrorKind::WouldBlock | ErrorKind::TimedOut => Self::Definitivo(Erro::Prazo),
            ErrorKind::UnexpectedEof
            | ErrorKind::BrokenPipe
            | ErrorKind::ConnectionReset
            | ErrorKind::NotConnected => Self::Caiu,
            _ => Self::Definitivo(Erro::Conversa(causa)),
        }
    }
}

fn em_partes(novos: &[Novo]) -> Vec<&[Novo]> {
    let mut partes = Vec::new();
    let mut resto = novos;
    while !resto.is_empty() {
        let mut bytes = 0;
        let cabem = resto
            .iter()
            .take(ITENS_POR_PEDIDO)
            .take_while(|novo| {
                bytes += tamanho(&novo.conteudo);
                bytes <= BYTES_POR_PEDIDO
            })
            .count();
        let (parte, depois) = resto.split_at(cabem.max(1));
        partes.push(parte);
        resto = depois;
    }
    partes
}

fn tamanho(conteudo: &Conteudo) -> usize {
    match conteudo {
        Conteudo::Imagem(caminho) => caminho.as_os_str().len(),
        Conteudo::Texto { titulo, texto } => texto.len() + titulo.as_ref().map_or(0, String::len),
        Conteudo::Documento {
            titulo,
            texto,
            arquivo,
        } => texto.len() + titulo.as_ref().map_or(0, String::len) + arquivo.as_os_str().len(),
    }
}

fn ao_lado_deste_programa() -> PathBuf {
    std::env::current_exe()
        .ok()
        .as_deref()
        .and_then(Path::parent)
        .map_or_else(
            || PathBuf::from(NOME_DO_PROGRAMA),
            |pasta| pasta.join(NOME_DO_PROGRAMA),
        )
}

fn ultimas_palavras(filho: &mut Child) -> String {
    let mut motivo = String::new();
    if let Some(erros) = filho.stderr.as_mut() {
        let _sem_motivo = erros.read_to_string(&mut motivo);
    }
    motivo.trim().to_owned()
}

fn resposta_trocada() -> Erro {
    Erro::Programa(Falha::Pedido("a resposta não combina com o pedido".into()))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn novo(bytes: usize) -> Novo {
        Novo {
            item: [0; 16].into(),
            conteudo: Conteudo::Texto {
                titulo: None,
                texto: "a".repeat(bytes),
            },
        }
    }

    fn partes(tamanhos: &[usize]) -> Vec<usize> {
        let novos: Vec<_> = tamanhos.iter().copied().map(novo).collect();
        em_partes(&novos).into_iter().map(<[Novo]>::len).collect()
    }

    #[test]
    fn muitos_itens_viram_pedidos_pequenos_sem_perder_nenhum() {
        assert_eq!(partes(&[1; 1200]), [500, 500, 200]);
        assert_eq!(partes(&[]), [0_usize; 0]);
    }

    #[test]
    fn texto_enorme_vai_sozinho() {
        assert_eq!(partes(&[1, BYTES_POR_PEDIDO + 1, 1, 1]), [1, 1, 2]);
    }
}
