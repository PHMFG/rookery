use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{BibliotecaId, Erro};

const NOME: &str = "biblioteca.json";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Endereco {
    pub biblioteca: BibliotecaId,
    pub caminho: PathBuf,
}

pub struct Ajustes {
    pasta: PathBuf,
}

impl Ajustes {
    pub fn do_usuario() -> Option<Self> {
        env::home_dir().map(|casa| Self::em(casa.join("Library/Application Support/Rookery")))
    }

    pub fn em(pasta: impl Into<PathBuf>) -> Self {
        Self {
            pasta: pasta.into(),
        }
    }

    pub fn biblioteca(&self) -> Option<Endereco> {
        let escrito = fs::read(self.pasta.join(NOME)).ok()?;
        serde_json::from_slice(&escrito).ok()
    }

    pub fn lembrar(&self, biblioteca: BibliotecaId, caminho: &Path) -> Result<(), Erro> {
        let caminho = fs::canonicalize(caminho).map_err(Erro::arquivo(caminho))?;
        let endereco = Endereco {
            biblioteca,
            caminho,
        };
        let escrito = serde_json::to_vec_pretty(&endereco).map_err(Erro::ConsultaIlegivel)?;
        fs::create_dir_all(&self.pasta).map_err(Erro::arquivo(&self.pasta))?;
        let destino = self.pasta.join(NOME);
        let provisorio = self.pasta.join(format!("{NOME}.{}", std::process::id()));
        fs::write(&provisorio, escrito).map_err(Erro::arquivo(&provisorio))?;
        fs::rename(&provisorio, &destino).map_err(Erro::arquivo(&destino))
    }
}
