use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use super::write_file;

pub const IDENTIFIER: &str = "com.exemplo.app";
const FILLER_FILES: usize = 40;

#[derive(Debug, PartialEq, Eq)]
enum Node {
    Folder(u32),
    File(u32, Vec<u8>),
    Symlink(PathBuf),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Snapshot(BTreeMap<PathBuf, Node>);

pub fn create_app(app: &Path, identifier: &str, version: &str) {
    let contents = app.join("Contents");
    write_file(
        &contents.join("Info.plist"),
        info(identifier, version).as_bytes(),
    );
    let program = contents.join("MacOS/exemplo");
    write_file(&program, format!("#!/bin/sh\necho {version}\n").as_bytes());
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755))
        .expect("o programa do teste vira executável");
    let resources = contents.join("Resources");
    write_file(&resources.join("versao"), version.as_bytes());
    write_file(&resources.join("ícones/ação.txt"), version.as_bytes());
    for number in 0..FILLER_FILES {
        let data = format!("{version} {number}\n").repeat(400);
        write_file(
            &resources.join(format!("folhas/{number}.txt")),
            data.as_bytes(),
        );
    }
    symlink("folhas/0.txt", resources.join("primeira")).expect("o atalho do teste é criado");
}

fn info(identifier: &str, version: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key><string>exemplo</string>
    <key>CFBundleIdentifier</key><string>{identifier}</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>{version}</string>
    <key>LSBackgroundOnly</key><true/>
</dict>
</plist>
"#
    )
}

pub fn snapshot(app: &Path) -> Snapshot {
    let mut nodes = BTreeMap::new();
    collect_nodes(app, app, &mut nodes);
    Snapshot(nodes)
}

fn collect_nodes(root: &Path, path: &Path, nodes: &mut BTreeMap<PathBuf, Node>) {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return;
    };
    let mode = metadata.permissions().mode() & 0o7777;
    let node = if metadata.is_symlink() {
        Node::Symlink(fs::read_link(path).expect("o atalho pode ser lido"))
    } else if metadata.is_dir() {
        for entry in fs::read_dir(path).expect("a pasta pode ser lida") {
            let entry = entry.expect("a pasta pode ser lida");
            collect_nodes(root, &entry.path(), nodes);
        }
        Node::Folder(mode)
    } else {
        Node::File(mode, fs::read(path).expect("o arquivo pode ser lido"))
    };
    let name = path.strip_prefix(root).expect("a peça fica dentro do app");
    nodes.insert(name.to_owned(), node);
}
