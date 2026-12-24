use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

const MAX_ADDRESS: usize = 103;

pub(crate) fn candidates(library: &Path) -> io::Result<Vec<PathBuf>> {
    let library = library.canonicalize()?;
    let temporary = format!("rookery-indexador-{:016x}.sock", hash(&library));
    let mut candidates = vec![
        library.join("indexador.sock"),
        std::env::temp_dir().join(temporary),
    ];
    candidates.retain(|address| address.as_os_str().len() <= MAX_ADDRESS);
    Ok(candidates)
}

fn hash(path: &Path) -> u64 {
    path.as_os_str()
        .as_bytes()
        .iter()
        .fold(0xCBF2_9CE4_8422_2325, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01B3)
        })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn the_fingerprint_is_the_same_in_every_program() {
        assert_eq!(hash(Path::new("foobar")), 0x8594_4171_F739_67E8);
    }

    #[test]
    fn different_paths_to_the_same_folder_give_the_same_address() {
        let folder = tempfile::tempdir().unwrap();
        let shortcut = folder.path().join("atalho");
        let library = folder.path().join("biblioteca");
        fs::create_dir(&library).unwrap();
        std::os::unix::fs::symlink(&library, &shortcut).unwrap();
        assert_eq!(
            candidates(&shortcut).unwrap(),
            candidates(&library).unwrap()
        );
    }

    #[test]
    fn a_too_long_address_is_not_offered() {
        let folder = tempfile::tempdir().unwrap();
        let long = folder.path().join("comprida".repeat(20));
        fs::create_dir(&long).unwrap();
        let candidates = candidates(&long).unwrap();
        assert_eq!(candidates.len(), 1);
        assert!(candidates[0].starts_with(std::env::temp_dir()));
    }
}
