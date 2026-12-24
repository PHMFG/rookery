use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use crate::Erro;

const FOLGA: u64 = 64 * 1024 * 1024;

pub(crate) fn exigir(pasta: &Path, bytes: u64) -> Result<(), Erro> {
    conferir(livre(pasta)?, bytes)
}

pub(crate) fn exigir_para_copia(pasta: &Path, origem: &Path) -> Result<(), Erro> {
    let arquivo = fs::metadata(origem).map_err(Erro::arquivo(origem))?;
    let destino = fs::metadata(pasta).map_err(Erro::arquivo(pasta))?;
    let mesmo_disco = arquivo.dev() == destino.dev();
    exigir(pasta, if mesmo_disco { 0 } else { arquivo.len() })
}

pub(crate) fn traduzir(causa: io::Error, caminho: &Path, bytes: u64) -> Erro {
    if causa.kind() == io::ErrorKind::StorageFull {
        Erro::DiscoCheio { faltam: bytes }
    } else {
        Erro::Arquivo {
            caminho: caminho.to_path_buf(),
            causa,
        }
    }
}

fn livre(pasta: &Path) -> Result<u64, Erro> {
    let disco =
        rustix::fs::statvfs(pasta).map_err(|causa| Erro::arquivo(pasta)(io::Error::from(causa)))?;
    Ok(disco.f_bavail.saturating_mul(disco.f_frsize))
}

fn conferir(livre: u64, bytes: u64) -> Result<(), Erro> {
    let preciso = bytes.saturating_add(FOLGA);
    if livre >= preciso {
        Ok(())
    } else {
        Err(Erro::DiscoCheio {
            faltam: preciso - livre,
        })
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn disco_cheio_diz_quanto_falta() {
        let erro = conferir(FOLGA, 10 * 1024 * 1024).unwrap_err();
        assert!(matches!(erro, Erro::DiscoCheio { faltam } if faltam == 10 * 1024 * 1024));
        assert!(erro.to_string().contains("faltam 10 MB"));
    }

    #[test]
    fn arquivo_que_cabe_e_aceito() {
        let pasta = tempfile::tempdir().unwrap();
        assert!(exigir(pasta.path(), 1).is_ok());
        assert!(matches!(
            exigir(pasta.path(), u64::MAX),
            Err(Erro::DiscoCheio { .. })
        ));
    }
}
