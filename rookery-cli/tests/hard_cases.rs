use std::path::Path;
use std::process::Command;

use rookery_store::{Author, Library, UserSettings};
use rusqlite::Connection;

fn rookery(casa: &Path, dentro: &Path, argumentos: &[&str]) -> (Option<i32>, String) {
    let saida = Command::new(env!("CARGO_BIN_EXE_rookery"))
        .args(argumentos)
        .current_dir(dentro)
        .env("HOME", casa)
        .env_remove("ROOKERY_LIBRARY")
        .output()
        .expect("o teste prepara o que precisa");
    let texto = [saida.stdout, saida.stderr].concat();
    (
        saida.status.code(),
        String::from_utf8_lossy(&texto).into_owned(),
    )
}

#[test]
fn dry_run_nao_atualiza_o_formato_da_biblioteca() {
    let casa = tempfile::tempdir().unwrap();
    let raiz = casa.path().join("biblioteca");
    std::fs::create_dir(&raiz).unwrap();
    let banco = Connection::open(raiz.join("rookery.db")).unwrap();
    banco
        .execute_batch(include_str!("../../rookery-store/src/migrations/1.sql"))
        .unwrap();
    banco
        .execute("INSERT INTO versao VALUES (1, 1)", [])
        .unwrap();
    let pasta = raiz.to_string_lossy().into_owned();
    let destino = casa.path().join("copia").to_string_lossy().into_owned();
    let versao = || -> u32 {
        banco
            .query_row("SELECT atual FROM versao", [], |linha| linha.get(0))
            .unwrap()
    };
    for argumentos in [
        vec!["rebuild", "--dry-run", "--library", &pasta],
        vec!["backup", &destino, "--dry-run", "--library", &pasta],
    ] {
        let resposta = rookery(casa.path(), casa.path(), &argumentos);
        assert_eq!(versao(), 1, "{argumentos:?}: {resposta:?}");
    }
}

#[test]
fn sample_nao_escreve_dentro_da_biblioteca_da_pessoa_nem_com_caminho_relativo() {
    let casa = tempfile::tempdir().unwrap();
    let raiz = casa.path().join("biblioteca");
    let biblioteca = Library::open_or_create(&raiz, Author::screen("galeria")).unwrap();
    UserSettings::at(casa.path().join("Library/Application Support/Rookery"))
        .remember(biblioteca.id(), biblioteca.folder())
        .unwrap();
    let absoluto = raiz.canonicalize().unwrap().join("teste");
    let absoluto = absoluto.to_string_lossy().into_owned();
    let recusado = rookery(casa.path(), &raiz, &["sample", &absoluto, "--items", "2"]);
    assert_eq!(recusado.0, Some(10), "{recusado:?}");
    let resposta = rookery(casa.path(), &raiz, &["sample", "teste", "--items", "2"]);
    assert_eq!(resposta.0, Some(10), "{resposta:?}");
}
