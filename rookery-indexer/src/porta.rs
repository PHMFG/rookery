use std::fs::{self, File, Permissions, TryLockError};
use std::io;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};

use crate::{Erro, endereco};

const TRAVA: &str = "indexador.trava";
const SO_O_DONO: u32 = 0o600;

pub(crate) struct Porta {
    pub escuta: UnixListener,
    pub endereco: PathBuf,
    _trava: File,
}

impl Porta {
    pub fn abrir(biblioteca: &Path) -> Result<Option<Self>, Erro> {
        let caminho = biblioteca.join(TRAVA);
        let trava = File::options()
            .create(true)
            .append(true)
            .open(&caminho)
            .map_err(Erro::arquivo(&caminho))?;
        match trava.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Ok(None),
            Err(TryLockError::Error(causa)) => return Err(Erro::arquivo(&caminho)(causa)),
        }
        let (escuta, endereco) = escutar(biblioteca).map_err(Erro::arquivo(biblioteca))?;
        Ok(Some(Self {
            escuta,
            endereco,
            _trava: trava,
        }))
    }
}

impl Drop for Porta {
    fn drop(&mut self) {
        tirar_ligacao(&self.endereco);
    }
}

fn escutar(biblioteca: &Path) -> io::Result<(UnixListener, PathBuf)> {
    let mut falha = io::ErrorKind::InvalidFilename.into();
    for endereco in endereco::possiveis(biblioteca)? {
        match escutar_em(&endereco) {
            Ok(escuta) => return Ok((escuta, endereco)),
            Err(causa) => falha = causa,
        }
    }
    Err(falha)
}

fn escutar_em(endereco: &Path) -> io::Result<UnixListener> {
    tirar_ligacao(endereco);
    let escuta = UnixListener::bind(endereco)?;
    fs::set_permissions(endereco, Permissions::from_mode(SO_O_DONO))?;
    Ok(escuta)
}

fn tirar_ligacao(endereco: &Path) {
    if fs::symlink_metadata(endereco).is_ok_and(|dados| dados.file_type().is_socket()) {
        let _ja_saiu = fs::remove_file(endereco);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_um_programa_por_biblioteca() {
        let pasta = tempfile::tempdir().unwrap();
        let primeira = Porta::abrir(pasta.path()).unwrap();
        assert!(primeira.is_some());
        assert!(Porta::abrir(pasta.path()).unwrap().is_none());
        drop(primeira);
        assert!(Porta::abrir(pasta.path()).unwrap().is_some());
    }

    #[test]
    fn ligacao_que_sobrou_de_uma_queda_e_trocada() {
        let pasta = tempfile::tempdir().unwrap();
        let sobra = pasta.path().join("indexador.sock");
        drop(UnixListener::bind(&sobra).unwrap());
        assert!(sobra.exists());
        let porta = Porta::abrir(pasta.path()).unwrap().unwrap();
        assert!(
            porta
                .endereco
                .starts_with(pasta.path().canonicalize().unwrap())
        );
    }

    #[test]
    fn arquivo_com_o_nome_da_ligacao_nunca_e_apagado() {
        let pasta = tempfile::tempdir().unwrap();
        let documento = pasta.path().join("indexador.sock");
        fs::write(&documento, "importante").unwrap();
        let porta = Porta::abrir(pasta.path()).unwrap().unwrap();
        assert!(porta.endereco.starts_with(std::env::temp_dir()));
        assert_eq!(fs::read_to_string(&documento).unwrap(), "importante");
    }
}
