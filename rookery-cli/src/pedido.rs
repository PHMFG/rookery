use std::collections::BTreeMap;
use std::env;
use std::io::{IsTerminal, Write, stderr};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rookery_store::{Ajustes, Efeito};

use crate::programa::{Comando, OPCOES_GERAIS, Opcao};
use crate::{Codigo, Falha};

pub const VARIAVEL_DA_BIBLIOTECA: &str = "ROOKERY_LIBRARY";
const ENTRE_AVISOS: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pedido {
    argumentos: Vec<String>,
    opcoes: BTreeMap<&'static str, String>,
}

impl Pedido {
    pub(crate) fn ler(
        comando: &Comando,
        escritos: impl IntoIterator<Item = String>,
    ) -> Result<Self, Falha> {
        let mut pedido = Self::default();
        let mut escritos = escritos.into_iter();
        while let Some(escrito) = escritos.next() {
            if escrito == "--" {
                pedido.argumentos.extend(escritos);
                break;
            }
            let Some(opcao) = escrito.strip_prefix("--") else {
                pedido.argumentos.push(escrito);
                continue;
            };
            let (nome, colado) = match opcao.split_once('=') {
                Some((nome, valor)) => (nome, Some(valor.to_owned())),
                None => (opcao, None),
            };
            let opcao = achar(comando, nome)?;
            let valor = match (opcao.valor, colado) {
                (None, None) => String::new(),
                (None, Some(_)) => {
                    return Err(errado(comando, format!("--{nome} não leva valor")));
                }
                (Some(_), Some(valor)) => valor,
                (Some(tipo), None) => escritos
                    .next()
                    .ok_or_else(|| errado(comando, format!("falta <{tipo}> depois de --{nome}")))?,
            };
            pedido.opcoes.insert(opcao.nome, valor);
        }
        pedido.conferir_quantidade(comando)?;
        Ok(pedido)
    }

    fn conferir_quantidade(&self, comando: &Comando) -> Result<(), Falha> {
        if self.tem("help") {
            return Ok(());
        }
        if let Some(sobra) = self.argumentos.get(comando.argumentos.len()) {
            return Err(errado(
                comando,
                format!("não sei o que fazer com \"{sobra}\""),
            ));
        }
        let falta = comando
            .argumentos
            .iter()
            .skip(self.argumentos.len())
            .find(|argumento| argumento.obrigatorio);
        match falta {
            Some(argumento) => Err(errado(comando, format!("falta <{}>", argumento.nome))),
            None => Ok(()),
        }
    }

    pub fn argumento(&self, posicao: usize) -> Option<&str> {
        self.argumentos.get(posicao).map(String::as_str)
    }

    pub fn tem(&self, opcao: &str) -> bool {
        self.opcoes.contains_key(opcao)
    }

    pub fn valor(&self, opcao: &str) -> Option<&str> {
        self.opcoes.get(opcao).map(String::as_str)
    }

    pub fn numero(&self, opcao: &str, padrao: usize) -> Result<usize, Falha> {
        self.valor(opcao).map_or(Ok(padrao), |escrito| {
            escrito.parse().map_err(|_| {
                Falha::nova(
                    Codigo::UsoErrado,
                    format!("--{opcao} precisa de um número, e veio \"{escrito}\""),
                    format!("use, por exemplo, --{opcao} {padrao}"),
                )
            })
        })
    }

    pub fn efeito(&self) -> Efeito {
        if self.tem("dry-run") {
            Efeito::Simular
        } else {
            Efeito::Gravar
        }
    }

    pub fn biblioteca(&self) -> Result<PathBuf, Falha> {
        self.valor("library")
            .map(PathBuf::from)
            .or_else(|| env::var_os(VARIAVEL_DA_BIBLIOTECA).map(PathBuf::from))
            .or_else(|| Some(Ajustes::do_usuario()?.biblioteca()?.caminho))
            .ok_or_else(|| {
                Falha::nova(
                    Codigo::BibliotecaNaoEncontrada,
                    "não sei onde está a biblioteca",
                    "diga a pasta com --library <pasta>",
                )
            })
    }

    pub fn progresso(&self, fazendo: &str) -> impl Fn(usize, usize) + Sync {
        let mostrar = !self.tem("json") && stderr().is_terminal();
        let ultimo = Mutex::new(Instant::now());
        let fazendo = fazendo.to_owned();
        move |feitos, total| {
            if !mostrar {
                return;
            }
            let Ok(mut ultimo) = ultimo.lock() else {
                return;
            };
            let acabou = feitos >= total;
            if acabou || ultimo.elapsed() >= ENTRE_AVISOS {
                *ultimo = Instant::now();
                let fim = if acabou { "\r\x1b[K" } else { "" };
                let _ = write!(stderr(), "\r{fazendo} {feitos} de {total}{fim}");
            }
        }
    }
}

fn achar(comando: &Comando, nome: &str) -> Result<&'static Opcao, Falha> {
    comando
        .opcoes
        .iter()
        .chain(&OPCOES_GERAIS)
        .find(|opcao| opcao.nome == nome)
        .ok_or_else(|| errado(comando, format!("a opção --{nome} não existe")))
}

fn errado(comando: &Comando, mensagem: String) -> Falha {
    Falha::nova(
        Codigo::UsoErrado,
        mensagem,
        format!("veja as opções com `{} --help`", comando.nome),
    )
}
