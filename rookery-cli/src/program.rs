use std::io::{Write, stderr, stdout};
use std::process::ExitCode;

use crate::{Codigo, Falha, Pedido, Resposta};

pub(crate) const OPCOES_GERAIS: [Opcao; 3] = [
    Opcao {
        nome: "library",
        valor: Some("pasta"),
        resumo: "A biblioteca a usar, se não for a de sempre",
    },
    Opcao {
        nome: "json",
        valor: None,
        resumo: "Responde em JSON, em um formato que não muda",
    },
    Opcao {
        nome: "help",
        valor: None,
        resumo: "Mostra a ajuda, com exemplos",
    },
];

pub struct Programa {
    pub nome: &'static str,
    pub versao: &'static str,
    pub resumo: &'static str,
    pub comandos: &'static [Comando],
}

pub struct Comando {
    pub nome: &'static str,
    pub resumo: &'static str,
    pub argumentos: &'static [Argumento],
    pub opcoes: &'static [Opcao],
    pub exemplos: &'static [&'static str],
    pub fazer: fn(&Pedido) -> Result<Resposta, Falha>,
}

pub struct Argumento {
    pub nome: &'static str,
    pub obrigatorio: bool,
    pub resumo: &'static str,
}

pub struct Opcao {
    pub nome: &'static str,
    pub valor: Option<&'static str>,
    pub resumo: &'static str,
}

impl Opcao {
    pub const SIMULAR: Self = Self {
        nome: "dry-run",
        valor: None,
        resumo: "Mostra o que faria, sem mudar nada",
    };
}

impl Programa {
    pub fn rodar(&self, escritos: impl IntoIterator<Item = String>) -> ExitCode {
        let escritos: Vec<String> = escritos.into_iter().collect();
        let em_json = escritos
            .iter()
            .take_while(|escrito| *escrito != "--")
            .any(|escrito| escrito == "--json");
        let nome = escritos
            .iter()
            .find(|escrito| !escrito.starts_with('-'))
            .cloned()
            .unwrap_or_default();
        let (saida, erro, codigo) = match (self.atender(&escritos), em_json) {
            (Ok(resposta), true) => {
                let codigo = resposta.codigo;
                (resposta.em_json(&nome).to_string(), String::new(), codigo)
            }
            (Ok(resposta), false) => (resposta.texto, String::new(), resposta.codigo),
            (Err(falha), true) => (
                falha.em_json(&nome).to_string(),
                String::new(),
                falha.codigo,
            ),
            (Err(falha), false) => {
                let texto = format!("{}: {}\n{}", self.nome, falha.mensagem, falha.proximo);
                (String::new(), texto, falha.codigo)
            }
        };
        if !saida.is_empty() {
            let _ = writeln!(stdout(), "{saida}");
        }
        if !erro.is_empty() {
            let _ = writeln!(stderr(), "{erro}");
        }
        ExitCode::from(codigo.numero())
    }

    fn atender(&self, escritos: &[String]) -> Result<Resposta, Falha> {
        let Some((primeiro, resto)) = escritos.split_first() else {
            return Ok(self.mostrar_ajuda());
        };
        match primeiro.as_str() {
            "help" | "--help" | "-h" => return self.ajudar(resto),
            "--version" | "-V" => {
                return Ok(Resposta::certa(
                    serde_json::json!({ "version": self.versao }),
                    format!("{} {}", self.nome, self.versao),
                ));
            }
            _ => {}
        }
        let comando = self.achar(primeiro)?;
        let pedido =
            Pedido::ler(comando, resto.iter().cloned()).map_err(|falha| self.completar(falha))?;
        if pedido.tem("help") {
            Ok(texto(self.ajuda_do_comando(comando)))
        } else {
            (comando.fazer)(&pedido)
        }
    }

    fn ajudar(&self, resto: &[String]) -> Result<Resposta, Falha> {
        match resto.iter().find(|escrito| !escrito.starts_with('-')) {
            Some(nome) => Ok(texto(self.ajuda_do_comando(self.achar(nome)?))),
            None => Ok(self.mostrar_ajuda()),
        }
    }

    fn mostrar_ajuda(&self) -> Resposta {
        texto(self.ajuda())
    }

    fn achar(&self, nome: &str) -> Result<&Comando, Falha> {
        self.comandos
            .iter()
            .find(|comando| comando.nome == nome)
            .ok_or_else(|| {
                let nomes: Vec<&str> = self.comandos.iter().map(|comando| comando.nome).collect();
                Falha::nova(
                    Codigo::UsoErrado,
                    format!("o comando \"{nome}\" não existe"),
                    format!("use um destes: {}", nomes.join(", ")),
                )
            })
    }

    fn completar(&self, falha: Falha) -> Falha {
        Falha {
            proximo: falha.proximo.replacen('`', &format!("`{} ", self.nome), 1),
            ..falha
        }
    }
}

fn texto(ajuda: String) -> Resposta {
    Resposta::certa(serde_json::json!({ "help": ajuda }), ajuda)
}
