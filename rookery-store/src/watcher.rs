use std::env;
use std::fs::{self, DirBuilder};
use std::io::ErrorKind;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rusqlite::Connection;

use crate::connection::{Uso, abrir_para_vigiar};
use crate::{BibliotecaId, Erro};

const RONDA: Duration = Duration::from_secs(1);
const SO_O_DONO: u32 = 0o700;

pub struct Vigia {
    conexao: Connection,
    visto: i64,
    campainha: UnixDatagram,
    caminho: PathBuf,
    _uso: Uso,
}

impl Vigia {
    pub(crate) fn abrir(pasta: &Path, biblioteca: BibliotecaId, uso: Uso) -> Result<Self, Erro> {
        let sala = sala(biblioteca);
        DirBuilder::new()
            .recursive(true)
            .mode(SO_O_DONO)
            .create(&sala)
            .map_err(Erro::arquivo(&sala))?;
        let caminho = sala.join(curto(BibliotecaId::novo()));
        let campainha = UnixDatagram::bind(&caminho).map_err(Erro::arquivo(&caminho))?;
        let conexao = abrir_para_vigiar(pasta)?;
        let visto = versao_dos_dados(&conexao)?;
        Ok(Self {
            conexao,
            visto,
            campainha,
            caminho,
            _uso: uso,
        })
    }

    pub fn esperar(&mut self, limite: Duration) -> Result<bool, Erro> {
        let fim = Instant::now().checked_add(limite);
        loop {
            let atual = versao_dos_dados(&self.conexao)?;
            if atual != self.visto {
                self.visto = atual;
                return Ok(true);
            }
            let falta = fim.map_or(RONDA, |fim| fim.saturating_duration_since(Instant::now()));
            if falta.is_zero() {
                return Ok(false);
            }
            self.escutar(falta.min(RONDA))?;
        }
    }

    fn escutar(&self, tempo: Duration) -> Result<(), Erro> {
        self.campainha
            .set_read_timeout(Some(tempo))
            .map_err(Erro::arquivo(&self.caminho))?;
        match self.campainha.recv(&mut [0; 1]) {
            Ok(_) => Ok(()),
            Err(causa)
                if matches!(
                    causa.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) =>
            {
                Ok(())
            }
            Err(causa) => Err(Erro::arquivo(&self.caminho)(causa)),
        }
    }
}

impl Drop for Vigia {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.caminho);
    }
}

pub(crate) fn tocar(biblioteca: BibliotecaId) {
    let (Ok(vizinhos), Ok(socket)) = (fs::read_dir(sala(biblioteca)), UnixDatagram::unbound())
    else {
        return;
    };
    let _ = socket.set_nonblocking(true);
    for vizinho in vizinhos.filter_map(Result::ok) {
        let caminho = vizinho.path();
        if let Err(causa) = socket.send_to(&[1], &caminho)
            && causa.kind() == ErrorKind::ConnectionRefused
        {
            let _ = fs::remove_file(&caminho);
        }
    }
}

fn sala(biblioteca: BibliotecaId) -> PathBuf {
    env::temp_dir().join(format!("rookery-{}", curto(biblioteca)))
}

fn curto(id: BibliotecaId) -> String {
    let [.., a, b, c, d] = id.bytes();
    format!("{a:02x}{b:02x}{c:02x}{d:02x}")
}

fn versao_dos_dados(conexao: &Connection) -> Result<i64, Erro> {
    let versao = conexao.query_row("PRAGMA main.data_version", [], |linha| linha.get(0))?;
    Ok(versao)
}
