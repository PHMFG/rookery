use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use minisign::{KeyAlgorithm, KeyPair, PublicKey, SecretKey, SecretKeyBox};
use rookery_update::{MANIFEST_NAME, SIGNATURE_NAME, describe, package};

use crate::TaskResult;

const KEY_FILE_NAME: &str = "atualizacao.key";
const OWNER_ONLY: u32 = 0o600;

pub(crate) fn create_key(arguments: &[String]) -> TaskResult<()> {
    let [folder] = arguments else {
        return Err("use: cargo xtask chave PASTA".into());
    };
    let path = key_path(Path::new(folder))?;
    println!("Escolha a senha da chave. Sem ela, a chave não serve.");
    let key_pair = KeyPair::generate_encrypted_keypair(KeyAlgorithm::Ed25519, None)?;
    save_key(&key_pair.sk, &path)?;
    println!("Chave privada: {}", path.display());
    println!("Chave pública: {}", key_pair.pk.to_base64());
    println!("Guarde a chave privada e a senha em dois lugares, fora de qualquer repositório.");
    println!("Se elas se perderem, os apps instalados não aceitam mais versões novas.");
    Ok(())
}

pub(crate) fn sign(arguments: &[String]) -> TaskResult<()> {
    let [app, key, release_notes, output] = arguments else {
        return Err("use: cargo xtask assinar APP CHAVE NOVIDADES PASTA_NOVA".into());
    };
    let release_notes = fs::read_to_string(release_notes)?;
    println!("Digite a senha da chave.");
    let key = SecretKeyBox::from_string(&fs::read_to_string(key)?)?.into_secret_key(None)?;
    let published = prepare_release(Path::new(app), &key, &release_notes, Path::new(output))?;
    println!("Ponha estes arquivos na publicação do GitHub:");
    for file in published {
        println!("  {}", file.display());
    }
    Ok(())
}

fn key_path(folder: &Path) -> TaskResult<PathBuf> {
    let folder = folder.canonicalize()?;
    if folder
        .ancestors()
        .any(|ancestor| ancestor.join(".git").exists())
    {
        return Err("a chave privada não pode ficar dentro de um repositório".into());
    }
    Ok(folder.join(KEY_FILE_NAME))
}

fn save_key(key: &SecretKey, path: &Path) -> TaskResult<()> {
    let text = key.to_box(None)?.into_string();
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(OWNER_ONLY)
        .open(path)?
        .write_all(text.as_bytes())?;
    Ok(())
}

fn prepare_release(
    app: &Path,
    key: &SecretKey,
    release_notes: &str,
    output: &Path,
) -> TaskResult<[PathBuf; 3]> {
    fs::create_dir(output)?;
    let archive = output.join(archive_name(app)?);
    package(app, &archive)?;
    let manifest = describe(&archive, release_notes)?;
    println!("{manifest}");
    let public_key = PublicKey::from_secret_key(key)?;
    let signature = minisign::sign(Some(&public_key), key, manifest.as_bytes(), None, None)?;
    let manifest_path = output.join(MANIFEST_NAME);
    let signature_path = output.join(SIGNATURE_NAME);
    fs::write(&manifest_path, manifest)?;
    fs::write(&signature_path, signature.into_string())?;
    Ok([archive, manifest_path, signature_path])
}

fn archive_name(app: &Path) -> TaskResult<String> {
    let name = app
        .file_stem()
        .and_then(|name| name.to_str())
        .ok_or("o app precisa ter um nome")?;
    let sanitized: String = name
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
        .collect();
    Ok(format!("{sanitized}.zip"))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    use minisign::{KeyAlgorithm, KeyPair, SignatureBox};

    use super::{archive_name, key_path, prepare_release, save_key};

    fn key_pair() -> KeyPair {
        KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).expect("o par é gerado")
    }

    fn build_app(app: &Path) {
        let info = r#"<plist version="1.0"><dict>
            <key>CFBundleIdentifier</key><string>com.exemplo.app</string>
            <key>CFBundleShortVersionString</key><string>1.2.3</string>
        </dict></plist>"#;
        fs::create_dir_all(app.join("Contents")).expect("a pasta é criada");
        fs::write(app.join("Contents/Info.plist"), info).expect("o Info.plist é gravado");
    }

    #[test]
    fn release_comes_out_with_a_signed_manifest() {
        let folder = tempfile::tempdir().unwrap();
        let app = folder.path().join("Meu Exemplo.app");
        build_app(&app);
        let key_pair = key_pair();
        let output = folder.path().join("saida");
        let [archive, manifest, signature] =
            prepare_release(&app, &key_pair.sk, "Mais rápido.\n", &output).unwrap();
        assert_eq!(archive.file_name().unwrap(), "Meu-Exemplo.zip");
        let manifest = fs::read(manifest).unwrap();
        let text = String::from_utf8(manifest.clone()).unwrap();
        assert!(text.contains(r#""versao": "1.2.3""#));
        assert!(text.contains(r#""novidades": "Mais rápido.""#));
        let signature = SignatureBox::from_string(&fs::read_to_string(signature).unwrap()).unwrap();
        let verified = minisign::verify(
            &key_pair.pk,
            &signature,
            std::io::Cursor::new(manifest),
            true,
            false,
            false,
        );
        assert!(verified.is_ok());
        assert!(prepare_release(&app, &key_pair.sk, "", &output).is_err());
    }

    #[test]
    fn private_key_does_not_go_into_a_repository() {
        let folder = tempfile::tempdir().unwrap();
        let inside = folder.path().join("a/b");
        fs::create_dir_all(&inside).unwrap();
        assert!(key_path(&inside).is_ok());
        fs::write(folder.path().join(".git"), "").unwrap();
        assert!(key_path(&inside).is_err());
    }

    #[test]
    fn private_key_opens_only_for_its_owner_and_is_never_overwritten() {
        let folder = tempfile::tempdir().unwrap();
        let path = key_path(folder.path()).unwrap();
        save_key(&key_pair().sk, &path).unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        assert!(save_key(&key_pair().sk, &path).is_err());
    }

    #[test]
    fn archive_name_has_no_spaces_or_accents() {
        let name = archive_name(Path::new("/x/Ação Já.app")).unwrap();
        assert!(name.is_ascii() && !name.contains(' '));
    }
}
