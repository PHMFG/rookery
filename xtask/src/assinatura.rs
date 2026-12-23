use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use minisign::{KeyAlgorithm, KeyPair, PublicKey, SecretKey, SecretKeyBox};
use rookery_update::{NOME_DA_ASSINATURA, NOME_DO_ANUNCIO, descrever, empacotar};

use crate::Resultado;

const NOME_DA_CHAVE: &str = "atualizacao.key";
const SO_O_DONO: u32 = 0o600;

pub(crate) fn criar_chave(argumentos: &[String]) -> Resultado<()> {
    let [pasta] = argumentos else {
        return Err("use: cargo xtask chave PASTA".into());
    };
    let caminho = lugar_da_chave(Path::new(pasta))?;
    println!("Escolha a senha da chave. Sem ela, a chave não serve.");
    let par = KeyPair::generate_encrypted_keypair(KeyAlgorithm::Ed25519, None)?;
    guardar_chave(&par.sk, &caminho)?;
    println!("Chave privada: {}", caminho.display());
    println!("Chave pública: {}", par.pk.to_base64());
    println!("Guarde a chave privada e a senha em dois lugares, fora de qualquer repositório.");
    println!("Se elas se perderem, os apps instalados não aceitam mais versões novas.");
    Ok(())
}

pub(crate) fn assinar(argumentos: &[String]) -> Resultado<()> {
    let [app, chave, novidades, saida] = argumentos else {
        return Err("use: cargo xtask assinar APP CHAVE NOVIDADES PASTA_NOVA".into());
    };
    let novidades = fs::read_to_string(novidades)?;
    println!("Digite a senha da chave.");
    let chave = SecretKeyBox::from_string(&fs::read_to_string(chave)?)?.into_secret_key(None)?;
    let publicados = preparar_publicacao(Path::new(app), &chave, &novidades, Path::new(saida))?;
    println!("Ponha estes arquivos na publicação do GitHub:");
    for arquivo in publicados {
        println!("  {}", arquivo.display());
    }
    Ok(())
}

fn lugar_da_chave(pasta: &Path) -> Resultado<PathBuf> {
    let pasta = pasta.canonicalize()?;
    if pasta.ancestors().any(|acima| acima.join(".git").exists()) {
        return Err("a chave privada não pode ficar dentro de um repositório".into());
    }
    Ok(pasta.join(NOME_DA_CHAVE))
}

fn guardar_chave(chave: &SecretKey, caminho: &Path) -> Resultado<()> {
    let texto = chave.to_box(None)?.into_string();
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(SO_O_DONO)
        .open(caminho)?
        .write_all(texto.as_bytes())?;
    Ok(())
}

fn preparar_publicacao(
    app: &Path,
    chave: &SecretKey,
    novidades: &str,
    saida: &Path,
) -> Resultado<[PathBuf; 3]> {
    fs::create_dir(saida)?;
    let pacote = saida.join(nome_do_pacote(app)?);
    empacotar(app, &pacote)?;
    let anuncio = descrever(&pacote, novidades)?;
    println!("{anuncio}");
    let publica = PublicKey::from_secret_key(chave)?;
    let assinatura = minisign::sign(Some(&publica), chave, anuncio.as_bytes(), None, None)?;
    let caminho_do_anuncio = saida.join(NOME_DO_ANUNCIO);
    let caminho_da_assinatura = saida.join(NOME_DA_ASSINATURA);
    fs::write(&caminho_do_anuncio, anuncio)?;
    fs::write(&caminho_da_assinatura, assinatura.into_string())?;
    Ok([pacote, caminho_do_anuncio, caminho_da_assinatura])
}

fn nome_do_pacote(app: &Path) -> Resultado<String> {
    let nome = app
        .file_stem()
        .and_then(|nome| nome.to_str())
        .ok_or("o app precisa ter um nome")?;
    let simples: String = nome
        .chars()
        .map(|letra| {
            if letra.is_ascii_alphanumeric() {
                letra
            } else {
                '-'
            }
        })
        .collect();
    Ok(format!("{simples}.zip"))
}

#[cfg(test)]
mod testes {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    use minisign::{KeyAlgorithm, KeyPair, SignatureBox};

    use super::{guardar_chave, lugar_da_chave, nome_do_pacote, preparar_publicacao};

    fn par() -> KeyPair {
        KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).expect("o par é gerado")
    }

    fn montar_app(app: &Path) {
        let info = r#"<plist version="1.0"><dict>
            <key>CFBundleIdentifier</key><string>com.exemplo.app</string>
            <key>CFBundleShortVersionString</key><string>1.2.3</string>
        </dict></plist>"#;
        fs::create_dir_all(app.join("Contents")).expect("a pasta é criada");
        fs::write(app.join("Contents/Info.plist"), info).expect("o Info.plist é gravado");
    }

    #[test]
    fn publicacao_sai_com_o_anuncio_assinado() {
        let pasta = tempfile::tempdir().unwrap();
        let app = pasta.path().join("Meu Exemplo.app");
        montar_app(&app);
        let par = par();
        let saida = pasta.path().join("saida");
        let [pacote, anuncio, assinatura] =
            preparar_publicacao(&app, &par.sk, "Mais rápido.\n", &saida).unwrap();
        assert_eq!(pacote.file_name().unwrap(), "Meu-Exemplo.zip");
        let anuncio = fs::read(anuncio).unwrap();
        let texto = String::from_utf8(anuncio.clone()).unwrap();
        assert!(texto.contains(r#""versao": "1.2.3""#));
        assert!(texto.contains(r#""novidades": "Mais rápido.""#));
        let assinatura =
            SignatureBox::from_string(&fs::read_to_string(assinatura).unwrap()).unwrap();
        let conferida = minisign::verify(
            &par.pk,
            &assinatura,
            std::io::Cursor::new(anuncio),
            true,
            false,
            false,
        );
        assert!(conferida.is_ok());
        assert!(preparar_publicacao(&app, &par.sk, "", &saida).is_err());
    }

    #[test]
    fn chave_privada_nao_entra_em_repositorio() {
        let pasta = tempfile::tempdir().unwrap();
        let dentro = pasta.path().join("a/b");
        fs::create_dir_all(&dentro).unwrap();
        assert!(lugar_da_chave(&dentro).is_ok());
        fs::write(pasta.path().join(".git"), "").unwrap();
        assert!(lugar_da_chave(&dentro).is_err());
    }

    #[test]
    fn chave_privada_so_abre_para_o_dono_e_nunca_e_sobrescrita() {
        let pasta = tempfile::tempdir().unwrap();
        let caminho = lugar_da_chave(pasta.path()).unwrap();
        guardar_chave(&par().sk, &caminho).unwrap();
        let modo = fs::metadata(&caminho).unwrap().permissions().mode();
        assert_eq!(modo & 0o777, 0o600);
        assert!(guardar_chave(&par().sk, &caminho).is_err());
    }

    #[test]
    fn nome_do_pacote_nao_tem_espaco_nem_acento() {
        let nome = nome_do_pacote(Path::new("/x/Ação Já.app")).unwrap();
        assert!(nome.is_ascii() && !nome.contains(' '));
    }
}
