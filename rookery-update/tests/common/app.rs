use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use super::escrever;

pub const IDENTIFICADOR: &str = "com.exemplo.app";
const FOLHAS: usize = 40;

#[derive(Debug, PartialEq, Eq)]
enum Peca {
    Pasta(u32),
    Arquivo(u32, Vec<u8>),
    Atalho(PathBuf),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Retrato(BTreeMap<PathBuf, Peca>);

pub fn montar_app(app: &Path, identificador: &str, versao: &str) {
    let conteudo = app.join("Contents");
    escrever(
        &conteudo.join("Info.plist"),
        info(identificador, versao).as_bytes(),
    );
    let programa = conteudo.join("MacOS/exemplo");
    escrever(&programa, format!("#!/bin/sh\necho {versao}\n").as_bytes());
    fs::set_permissions(&programa, fs::Permissions::from_mode(0o755))
        .expect("o programa do teste vira executável");
    let recursos = conteudo.join("Resources");
    escrever(&recursos.join("versao"), versao.as_bytes());
    escrever(&recursos.join("ícones/ação.txt"), versao.as_bytes());
    for numero in 0..FOLHAS {
        let dados = format!("{versao} {numero}\n").repeat(400);
        escrever(
            &recursos.join(format!("folhas/{numero}.txt")),
            dados.as_bytes(),
        );
    }
    symlink("folhas/0.txt", recursos.join("primeira")).expect("o atalho do teste é criado");
}

fn info(identificador: &str, versao: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key><string>exemplo</string>
    <key>CFBundleIdentifier</key><string>{identificador}</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>{versao}</string>
    <key>LSBackgroundOnly</key><true/>
</dict>
</plist>
"#
    )
}

pub fn retratar(app: &Path) -> Retrato {
    let mut pecas = BTreeMap::new();
    guardar_pecas(app, app, &mut pecas);
    Retrato(pecas)
}

fn guardar_pecas(raiz: &Path, caminho: &Path, pecas: &mut BTreeMap<PathBuf, Peca>) {
    let Ok(dados) = fs::symlink_metadata(caminho) else {
        return;
    };
    let modo = dados.permissions().mode() & 0o7777;
    let peca = if dados.is_symlink() {
        Peca::Atalho(fs::read_link(caminho).expect("o atalho pode ser lido"))
    } else if dados.is_dir() {
        for entrada in fs::read_dir(caminho).expect("a pasta pode ser lida") {
            let entrada = entrada.expect("a pasta pode ser lida");
            guardar_pecas(raiz, &entrada.path(), pecas);
        }
        Peca::Pasta(modo)
    } else {
        Peca::Arquivo(modo, fs::read(caminho).expect("o arquivo pode ser lido"))
    };
    let nome = caminho
        .strip_prefix(raiz)
        .expect("a peça fica dentro do app");
    pecas.insert(nome.to_owned(), peca);
}
