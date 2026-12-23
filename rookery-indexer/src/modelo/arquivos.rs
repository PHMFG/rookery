use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::{Falha, hexadecimal};

const LIDOS_POR_VEZ: usize = 1024 * 1024;

pub(super) struct Arquivo {
    nome: &'static str,
    bytes: u64,
    soma: &'static str,
}

pub(super) const PESOS: Arquivo = Arquivo {
    nome: "model.safetensors",
    bytes: 1_488_915_288,
    soma: "197a32965d4b1105faf060417baa899e193fb73cd401f42ec9295234d5553d79",
};

pub(super) const VOCABULARIO: Arquivo = Arquivo {
    nome: "tokenizer.json",
    bytes: 32170510,
    soma: "4d777ef5bdc1aa36227abdfb77c3e49e7b9c892d16e1b6bda41c393504828be4",
};

impl Arquivo {
    pub fn achar(&self, pasta: &Path) -> Result<PathBuf, Falha> {
        let caminho = pasta.join(self.nome);
        match fs::metadata(&caminho) {
            Ok(dados) if dados.len() == self.bytes => Ok(caminho),
            Ok(dados) => Err(Falha::Modelo(format!(
                "{} tem {} bytes, e o certo são {}",
                self.nome,
                dados.len(),
                self.bytes
            ))),
            Err(causa) if causa.kind() == io::ErrorKind::NotFound => Err(Falha::SemModelo),
            Err(causa) => Err(Falha::Modelo(format!("{}: {causa}", self.nome))),
        }
    }

    fn conferir(&self, pasta: &Path) -> Result<(), Falha> {
        let soma = somar(&self.achar(pasta)?)
            .map_err(|causa| Falha::Modelo(format!("{}: {causa}", self.nome)))?;
        if soma == self.soma {
            Ok(())
        } else {
            Err(Falha::Modelo(format!(
                "a soma de {} não confere",
                self.nome
            )))
        }
    }
}

pub fn conferir_modelo(pasta: &Path) -> Result<(), Falha> {
    VOCABULARIO.conferir(pasta)?;
    PESOS.conferir(pasta)
}

fn somar(caminho: &Path) -> io::Result<String> {
    let mut arquivo = File::open(caminho)?;
    let mut soma = Sha256::new();
    let mut parte = vec![0; LIDOS_POR_VEZ];
    loop {
        match arquivo.read(&mut parte)? {
            0 => return Ok(hexadecimal::escrever(&soma.finalize())),
            lidos => soma.update(&parte[..lidos]),
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const OLA: Arquivo = Arquivo {
        nome: "ola.txt",
        bytes: 3,
        soma: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    };

    #[test]
    fn arquivo_certo_passa_e_trocado_e_recusado() {
        let pasta = tempfile::tempdir().unwrap();
        assert_eq!(OLA.conferir(pasta.path()), Err(Falha::SemModelo));
        fs::write(pasta.path().join(OLA.nome), "abc").unwrap();
        assert_eq!(OLA.conferir(pasta.path()), Ok(()));
        fs::write(pasta.path().join(OLA.nome), "abd").unwrap();
        assert!(matches!(OLA.conferir(pasta.path()), Err(Falha::Modelo(_))));
        fs::write(pasta.path().join(OLA.nome), "ab").unwrap();
        assert!(matches!(OLA.achar(pasta.path()), Err(Falha::Modelo(_))));
    }
}
