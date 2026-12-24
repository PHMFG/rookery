use std::ffi::OsString;
use std::io::{self, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::{self, ExitCode};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::collection::Acervo;
use crate::listener::Porta;
use crate::model::conferir_modelo;
use crate::protocol::{Conversa, Pedido, Recebido, Resposta, VERSAO};
use crate::reading_desk::{AbrirLeitor, Mesa, preparar, preparar_a_fila, trancar};
use crate::workbench::{Bancada, Leitura};
use crate::{Erro, Falha, Leitor, NAO_ABRIU, Onde, Vetor};

const MENOR_DESCANSO: Duration = Duration::from_secs(1);
const PRAZO_DA_CONVERSA: Duration = Duration::from_secs(10);
const PRAZO_DO_MODELO: Duration = Duration::from_secs(120);
const ENTRE_TENTATIVAS: Duration = Duration::from_millis(10);
const CAIU: i32 = 3;

pub fn programa(abrir: fn(&Path) -> Result<Box<dyn Leitor>, Falha>) -> ExitCode {
    let argumentos: Vec<OsString> = std::env::args_os().skip(1).collect();
    let [biblioteca, modelo, descanso] = argumentos.as_slice() else {
        return desistir("use: rookery-indexer BIBLIOTECA MODELO DESCANSO_EM_MILISSEGUNDOS");
    };
    let Some(descanso) = descanso.to_str().and_then(|texto| texto.parse().ok()) else {
        return desistir("o descanso é um número de milissegundos");
    };
    let modelo = PathBuf::from(modelo);
    match servir(
        Path::new(biblioteca),
        modelo,
        Duration::from_millis(descanso),
        abrir,
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(erro) => desistir(&erro.to_string()),
    }
}

fn desistir(motivo: &str) -> ExitCode {
    let _sem_quem_ler = writeln!(io::stderr(), "{motivo}");
    ExitCode::from(NAO_ABRIU)
}

fn servir(
    biblioteca: &Path,
    modelo: PathBuf,
    descanso: Duration,
    abrir: fn(&Path) -> Result<Box<dyn Leitor>, Falha>,
) -> Result<(), Erro> {
    let Some(porta) = Porta::abrir(biblioteca)? else {
        return Ok(());
    };
    let acervo = Acervo::abrir(biblioteca).map_err(Erro::Programa)?;
    let escuta = porta
        .escuta
        .try_clone()
        .map_err(Erro::arquivo(&porta.endereco))?;
    let balcao = Arc::new(Balcao {
        bancada: Bancada::nova(),
        acervo: Arc::new(Mutex::new(acervo)),
        modelo: modelo.clone(),
    });
    let bancada = Arc::clone(&balcao.bancada);
    abrir_as_linhas(&balcao, escuta, Box::new(move || abrir(&modelo)));
    bancada.esperar_descanso(descanso.max(MENOR_DESCANSO));
    drop(porta);
    Ok(())
}

fn abrir_as_linhas(balcao: &Arc<Balcao>, escuta: UnixListener, abrir: AbrirLeitor) {
    let (bancada, acervo) = (Arc::clone(&balcao.bancada), Arc::clone(&balcao.acervo));
    essencial(move || Mesa::nova(bancada, acervo, abrir).trabalhar());
    let (bancada, acervo) = (Arc::clone(&balcao.bancada), Arc::clone(&balcao.acervo));
    essencial(move || preparar_a_fila(&bancada, &acervo));
    let balcao = Arc::clone(balcao);
    essencial(move || balcao.receber(&escuta));
}

fn essencial(linha: impl FnOnce() + Send + 'static) {
    thread::spawn(move || {
        let _parou = catch_unwind(AssertUnwindSafe(linha));
        process::exit(CAIU);
    });
}

#[derive(PartialEq, Eq)]
enum Depois {
    Continuar,
    DarLugar,
}

struct Balcao {
    bancada: Arc<Bancada>,
    acervo: Arc<Mutex<Acervo>>,
    modelo: PathBuf,
}

impl Balcao {
    fn receber(self: &Arc<Self>, escuta: &UnixListener) {
        for ligacao in escuta.incoming() {
            let Ok(ligacao) = ligacao else {
                thread::sleep(ENTRE_TENTATIVAS);
                continue;
            };
            let trabalho = self.bancada.comecar();
            let balcao = Arc::clone(self);
            thread::spawn(move || {
                let _quem_pediu_foi_embora = balcao.atender(ligacao);
                drop(trabalho);
            });
        }
    }

    fn atender(&self, ligacao: UnixStream) -> io::Result<()> {
        let mut conversa = Conversa::nova(ligacao, Instant::now() + PRAZO_DA_CONVERSA);
        let (resposta, depois) = match conversa.receber()? {
            Recebido::Entendido(pedido) => {
                self.bancada.acordar();
                let resposta = self.responder(pedido).unwrap_or_else(Resposta::Falha);
                (resposta, Depois::Continuar)
            }
            Recebido::OutraVersao(versao) => {
                let depois = if versao > VERSAO {
                    Depois::DarLugar
                } else {
                    Depois::Continuar
                };
                let falha = Falha::Versao { programa: VERSAO };
                (Resposta::Falha(falha), depois)
            }
        };
        conversa.adiar(Instant::now() + PRAZO_DA_CONVERSA);
        let enviada = conversa.enviar(&resposta);
        if depois == Depois::DarLugar {
            self.bancada.fechar();
        }
        enviada
    }

    fn responder(&self, pedido: Pedido) -> Result<Resposta, Falha> {
        match pedido {
            Pedido::Aquecer => {
                self.ler(Leitura::Frase(String::new()))?;
                Ok(Resposta::Feito)
            }
            Pedido::LerFrase(frase) => self.ler(Leitura::Frase(frase)).map(Resposta::Vetor),
            Pedido::LerConteudo(conteudo) => self.ler(preparar(conteudo)?).map(Resposta::Vetor),
            Pedido::LerGuardado(item) => {
                trancar(&self.acervo).vetor_de(item).map(Resposta::Guardado)
            }
            Pedido::Pesquisar {
                frase,
                quantos,
                onde,
            } => self.proximos(&self.ler(Leitura::Frase(frase))?, quantos, &onde),
            Pedido::Proximos {
                vetor,
                quantos,
                onde,
            } => self.proximos(&vetor, quantos, &onde),
            Pedido::Indexar(novos) => {
                trancar(&self.acervo).enfileirar(&novos)?;
                self.bancada.avisar();
                Ok(Resposta::Feito)
            }
            Pedido::Esquecer(itens) => {
                trancar(&self.acervo).esquecer(&itens)?;
                Ok(Resposta::Feito)
            }
            Pedido::EsquecerDescricao(itens) => {
                trancar(&self.acervo).esquecer_descricao(&itens)?;
                Ok(Resposta::Feito)
            }
            Pedido::Faltam(itens) => trancar(&self.acervo).faltam(itens).map(Resposta::Itens),
            Pedido::Situacao => trancar(&self.acervo).situacao().map(Resposta::Situacao),
            Pedido::ConferirModelo => {
                conferir_modelo(&self.modelo)?;
                Ok(Resposta::Feito)
            }
        }
    }

    fn proximos(&self, vetor: &Vetor, quantos: usize, onde: &Onde) -> Result<Resposta, Falha> {
        trancar(&self.acervo)
            .proximos(vetor, quantos, onde)
            .map(Resposta::Achados)
    }

    fn ler(&self, leitura: Leitura) -> Result<Vetor, Falha> {
        self.bancada
            .pedir(leitura)
            .recv_timeout(PRAZO_DO_MODELO)
            .unwrap_or_else(|_| process::exit(CAIU))
    }
}
