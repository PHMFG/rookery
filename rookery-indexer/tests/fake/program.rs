use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use rookery_indexer::{Falha, Imagem, Leitor, NUMEROS, Vetor, programa};

const SENTIDOS: [&[&str]; 3] = [
    &["gato", "gatos", "felino"],
    &["carro", "carros", "automóvel"],
    &["praia", "mar", "areia"],
];

fn main() -> ExitCode {
    programa(|pasta| {
        if !pasta.exists() {
            return Err(Falha::SemModelo);
        }
        anotar(&pasta.join("aberturas"))?;
        Ok(Box::new(Falso {
            pasta: pasta.to_path_buf(),
        }))
    })
}

struct Falso {
    pasta: PathBuf,
}

impl Leitor for Falso {
    fn ler_frase(&self, frase: &str) -> Result<Vetor, Falha> {
        match frase {
            "derrubar" => std::process::exit(9),
            "travar" => thread::sleep(Duration::from_secs(3600)),
            _ => {}
        }
        Ok(vetor(frase))
    }

    fn ler_texto(
        &self,
        titulo: Option<&str>,
        texto: &str,
        pausa: &mut dyn FnMut(),
    ) -> Result<Vetor, Falha> {
        self.demorar(pausa)?;
        if texto == "derrubar" {
            std::process::exit(9);
        }
        Ok(vetor(&format!("{} {texto}", titulo.unwrap_or_default())))
    }

    fn ler_imagem(&self, imagem: &Imagem, pausa: &mut dyn FnMut()) -> Result<Vetor, Falha> {
        self.demorar(pausa)?;
        let media = |canal| {
            let canal = imagem.cores().iter().skip(canal).step_by(3);
            canal.map(|cor| u64::from(*cor)).sum::<u64>()
        };
        let [vermelho, verde, azul] = [0, 1, 2].map(media);
        Ok(if vermelho > verde && vermelho > azul {
            vetor("carro")
        } else if azul > verde {
            vetor("praia")
        } else {
            vetor("gato")
        })
    }
}

impl Falso {
    fn demorar(&self, pausa: &mut dyn FnMut()) -> Result<(), Falha> {
        anotar(&self.pasta.join("leituras"))?;
        let passos = fs::read_to_string(self.pasta.join("passos"))
            .ok()
            .and_then(|passos| passos.trim().parse().ok())
            .unwrap_or(0);
        for _ in 0..passos {
            thread::sleep(Duration::from_millis(10));
            pausa();
        }
        Ok(())
    }
}

fn anotar(caminho: &Path) -> Result<(), Falha> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(caminho)
        .and_then(|mut arquivo| writeln!(arquivo, "{}", std::process::id()))
        .map_err(|causa| Falha::Modelo(causa.to_string()))
}

fn vetor(texto: &str) -> Vetor {
    let mut numeros = vec![0.01; NUMEROS];
    for palavra in texto.split_whitespace() {
        let sentido = SENTIDOS
            .iter()
            .position(|sentido| sentido.contains(&palavra));
        let lugar = sentido.unwrap_or_else(|| {
            let soma: usize = palavra.bytes().map(usize::from).sum();
            SENTIDOS.len() + soma % (256 - SENTIDOS.len())
        });
        numeros[lugar] += 1.0;
    }
    Vetor::novo(&numeros).expect("os números do leitor falso são finitos")
}
