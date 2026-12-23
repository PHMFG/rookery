use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

const MAIOR_ENDERECO: usize = 103;

pub(crate) fn possiveis(biblioteca: &Path) -> io::Result<Vec<PathBuf>> {
    let biblioteca = biblioteca.canonicalize()?;
    let temporario = format!("rookery-indexador-{:016x}.sock", resumo(&biblioteca));
    let mut possiveis = vec![
        biblioteca.join("indexador.sock"),
        std::env::temp_dir().join(temporario),
    ];
    possiveis.retain(|endereco| endereco.as_os_str().len() <= MAIOR_ENDERECO);
    Ok(possiveis)
}

fn resumo(caminho: &Path) -> u64 {
    caminho
        .as_os_str()
        .as_bytes()
        .iter()
        .fold(0xCBF2_9CE4_8422_2325, |resumo, byte| {
            (resumo ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01B3)
        })
}

#[cfg(test)]
mod testes {
    use std::fs;

    use super::*;

    #[test]
    fn o_resumo_e_o_mesmo_em_qualquer_programa() {
        assert_eq!(resumo(Path::new("foobar")), 0x8594_4171_F739_67E8);
    }

    #[test]
    fn caminhos_diferentes_da_mesma_pasta_dao_o_mesmo_endereco() {
        let pasta = tempfile::tempdir().unwrap();
        let atalho = pasta.path().join("atalho");
        let biblioteca = pasta.path().join("biblioteca");
        fs::create_dir(&biblioteca).unwrap();
        std::os::unix::fs::symlink(&biblioteca, &atalho).unwrap();
        assert_eq!(possiveis(&atalho).unwrap(), possiveis(&biblioteca).unwrap());
    }

    #[test]
    fn endereco_comprido_demais_nao_e_oferecido() {
        let pasta = tempfile::tempdir().unwrap();
        let comprida = pasta.path().join("comprida".repeat(20));
        fs::create_dir(&comprida).unwrap();
        let possiveis = possiveis(&comprida).unwrap();
        assert_eq!(possiveis.len(), 1);
        assert!(possiveis[0].starts_with(std::env::temp_dir()));
    }
}
