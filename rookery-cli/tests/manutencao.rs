use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use rookery_store::{Autor, Biblioteca};
use rusqlite::Connection;
use serde_json::Value;
use tempfile::TempDir;

struct Casa {
    raiz: TempDir,
}

impl Casa {
    fn nova() -> Self {
        let raiz = tempfile::tempdir().expect("a pasta de teste é criada");
        let casa = Self { raiz };
        let origem = casa.raiz.path().join("carta secreta.txt");
        fs::write(&origem, "querido diário").expect("o arquivo de teste é escrito");
        let mut biblioteca = Biblioteca::abrir_ou_criar(casa.biblioteca(), Autor::tela("galeria"))
            .expect("a biblioteca é criada");
        let item = biblioteca
            .guardar(&origem)
            .expect("o arquivo é guardado")
            .item();
        biblioteca
            .etiquetar(&[item], &["amor proibido"])
            .expect("a etiqueta entra");
        casa
    }

    fn biblioteca(&self) -> std::path::PathBuf {
        self.raiz.path().join("biblioteca")
    }

    fn rodar(&self, argumentos: &[&str]) -> Output {
        rookery(self.raiz.path(), argumentos)
            .env("ROOKERY_LIBRARY", self.biblioteca())
            .output()
            .expect("o programa roda")
    }

    fn json(&self, argumentos: &[&str]) -> (i32, Value) {
        let saida = self.rodar(&[argumentos, &["--json"]].concat());
        ler_json(&saida)
    }
}

fn rookery(casa: &Path, argumentos: &[&str]) -> Command {
    let mut comando = Command::new(env!("CARGO_BIN_EXE_rookery"));
    comando
        .args(argumentos)
        .env("HOME", casa)
        .env_remove("ROOKERY_LIBRARY");
    comando
}

fn ler_json(saida: &Output) -> (i32, Value) {
    assert!(saida.stderr.is_empty(), "{}", texto(&saida.stderr));
    let codigo = saida.status.code().expect("o programa termina sozinho");
    let lido = serde_json::from_slice(&saida.stdout).expect("a resposta é JSON");
    (codigo, lido)
}

fn texto(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn check_avisa_que_ha_copia_de_outra_biblioteca_sem_dizer_que_e_problema() {
    let casa = Casa::nova();
    let abrir = |pasta: &Path| Biblioteca::abrir_ou_criar(pasta, Autor::tela("galeria")).unwrap();
    let copia = abrir(&casa.biblioteca()).copiar_o_dia().unwrap().unwrap();
    let (_, antes) = casa.json(&["check"]);
    assert_eq!(antes["data"]["other_library_copy"], Value::Null);

    let nova = Casa::nova();
    drop(abrir(&nova.biblioteca()));
    fs::copy(
        nova.biblioteca().join("rookery.db"),
        casa.biblioteca().join("rookery.db"),
    )
    .unwrap();
    let (codigo, relato) = casa.json(&["check"]);
    assert_eq!(
        (codigo, &relato["data"]["healthy"]),
        (0, &Value::Bool(true))
    );
    let aviso = &relato["data"]["other_library_copy"];
    assert_eq!(aviso["path"], copia.to_str().unwrap());
    assert_eq!(aviso["items"], 1);
    let dia = aviso["date"].as_str().unwrap();
    assert!(copia.ends_with(format!("dia-{dia}.db")), "{dia}");

    let escrito = texto(&casa.rodar(&["check"]).stdout);
    for trecho in ["Tudo bem", dia, "1 item", "rookery restore"] {
        assert!(escrito.contains(trecho), "falta {trecho}: {escrito}");
    }

    let vazia = casa.raiz.path().join("vazia");
    drop(abrir(&vazia));
    fs::copy(
        vazia.join("rookery.db"),
        casa.biblioteca().join("rookery.db"),
    )
    .unwrap();
    let escrito = texto(&casa.rodar(&["check"]).stdout);
    assert!(escrito.contains("rookery repair"), "{escrito}");
    assert!(!escrito.contains("rookery restore"), "{escrito}");
}

#[test]
fn check_diz_que_esta_tudo_bem_e_acha_o_que_sumiu() {
    let casa = Casa::nova();
    let (codigo, tudo_bem) = casa.json(&["check"]);
    assert_eq!((codigo, &tudo_bem["ok"]), (0, &Value::Bool(true)));
    assert_eq!(tudo_bem["format"], 1);
    assert_eq!(tudo_bem["data"]["items"], 1);
    fs::remove_dir_all(casa.biblioteca().join("originais")).unwrap();
    let (codigo, faltando) = casa.json(&["check", "--quick"]);
    assert_eq!((codigo, &faltando["code"]), (1, &"problems_found".into()));
    assert_eq!(faltando["data"]["problems"][0]["code"], "file_missing");
    let legivel = casa.rodar(&["check"]);
    assert!(texto(&legivel.stdout).contains("1 arquivo sumiu"));
}

#[test]
fn repair_simula_conserta_e_guarda_uma_copia() {
    let casa = Casa::nova();
    let banco = Connection::open(casa.biblioteca().join("rookery.db")).unwrap();
    banco
        .execute("INSERT INTO busca (busca) VALUES ('delete-all')", [])
        .unwrap();
    drop(banco);
    let (codigo, plano) = casa.json(&["repair", "--dry-run"]);
    assert_eq!(codigo, 0);
    assert_eq!(plano["data"]["applied"], false);
    assert_eq!(plano["data"]["changes"][0]["code"], "index_outdated");
    assert_eq!(casa.json(&["check"]).0, 1);
    let (codigo, feito) = casa.json(&["repair"]);
    assert_eq!((codigo, &feito["data"]["applied"]), (0, &Value::Bool(true)));
    let copia = feito["data"]["backup"].as_str().unwrap();
    assert!(Path::new(copia).is_file());
    assert_eq!(casa.json(&["check"]).0, 0);
}

#[test]
fn repair_diz_que_copia_voltou_e_quando_nada_volta() {
    let casa = Casa::nova();
    let banco = casa.biblioteca().join("rookery.db");
    let copia = Biblioteca::abrir(casa.biblioteca(), Autor::tela("galeria"))
        .and_then(|biblioteca| biblioteca.copiar_o_dia())
        .unwrap()
        .unwrap();
    fs::remove_file(&banco).unwrap();
    let escrito = |argumentos: &[&str]| texto(&casa.rodar(argumentos).stdout);
    assert!(escrito(&["check"]).contains("espere terminar"));
    assert!(escrito(&["repair", "--dry-run"]).contains("O banco voltaria à cópia de 20"));
    let feito = escrito(&["repair"]);
    let dia = copia.file_stem().unwrap().to_str().unwrap();
    let dia = dia.trim_start_matches("dia-");
    let frase = format!("O banco voltou à cópia de {dia}, com 1 item:");
    assert!(feito.contains(&frase), "{feito}");
    assert_eq!(casa.json(&["repair"]).1["data"]["restored"], Value::Null);

    fs::remove_file(&banco).unwrap();
    fs::write(casa.biblioteca().join("miniaturas.db"), [9; 20_000]).unwrap();
    let (_, relato) = casa.json(&["repair"]);
    let miniaturas = relato["data"]["thumbnails_backup"].as_str().unwrap();
    assert_eq!(fs::read(miniaturas).unwrap(), [9; 20_000]);

    Connection::open(casa.biblioteca().join("miniaturas.db"))
        .and_then(|conexao| {
            let sem_dono = "INSERT INTO miniatura VALUES (zeroblob(32), x'FFD8FF')";
            conexao.execute(sem_dono, [])
        })
        .unwrap();
    let feito = escrito(&["repair"]);
    let frase = "1 miniatura sem original ficou guardada";
    assert!(feito.contains(frase), "{feito}");

    fs::remove_file(&banco).unwrap();
    let (_, relato) = casa.json(&["repair", "--dry-run"]);
    let volta = &relato["data"]["restored"];
    assert_eq!(
        (&volta["from"], &volta["items"]),
        (&"copy".into(), &1.into())
    );
    fs::remove_dir_all(casa.biblioteca().join("copias")).unwrap();
    let feito = escrito(&["repair"]);
    assert!(feito.contains("Não há cópia que dê para abrir"), "{feito}");
}

#[test]
fn repair_recusa_a_biblioteca_aberta_e_check_nao() {
    let casa = Casa::nova();
    let _aberta = Biblioteca::abrir(casa.biblioteca(), Autor::tela("galeria")).unwrap();
    assert_eq!(casa.json(&["check"]).0, 0);
    assert_eq!(casa.json(&["status"]).1["data"]["in_use"], true);
    let (codigo, recusa) = casa.json(&["repair"]);
    assert_eq!((codigo, &recusa["code"]), (4, &"library_in_use".into()));
    assert!(!recusa["error"]["next"].as_str().unwrap().is_empty());
}

#[test]
fn backup_e_restore_trazem_o_arquivo_perdido_de_volta() {
    let casa = Casa::nova();
    let copia = casa.raiz.path().join("copia");
    let destino = copia.to_str().unwrap();
    let (_, plano) = casa.json(&["backup", destino, "--dry-run"]);
    assert_eq!(plano["data"]["files"], 1);
    assert!(!copia.exists());
    assert_eq!(casa.json(&["backup", destino]).0, 0);
    let (codigo, ocupada) = casa.json(&["backup", destino]);
    assert_eq!((codigo, &ocupada["code"]), (10, &"conflict".into()));
    fs::remove_dir_all(casa.biblioteca().join("originais")).unwrap();
    let (_, plano) = casa.json(&["restore", destino, "--dry-run"]);
    assert_eq!(plano["data"]["files"], 1);
    assert_eq!(casa.json(&["check"]).0, 1);
    assert_eq!(casa.json(&["restore", destino]).0, 0);
    assert_eq!(casa.json(&["check"]).0, 0);
}

#[test]
fn rebuild_refaz_uma_parte_ou_tudo() {
    let casa = Casa::nova();
    let (_, tudo) = casa.json(&["rebuild"]);
    assert_eq!(tudo["data"]["indexed_items"], 1);
    assert_eq!(tudo["data"]["thumbnails"], 0);
    let (_, indice) = casa.json(&["rebuild", "index"]);
    assert_eq!(indice["data"]["thumbnails"], Value::Null);
    assert_eq!(casa.json(&["rebuild", "tudo"]).0, 2);
}

#[test]
fn diagnose_nao_conta_nada_da_pessoa() {
    let casa = Casa::nova();
    for argumentos in [&["diagnose"][..], &["diagnose", "--json"]] {
        let saida = texto(&casa.rodar(argumentos).stdout);
        for segredo in [
            "carta",
            "secreta",
            "amor",
            "diário",
            casa.raiz.path().to_str().unwrap(),
        ] {
            assert!(!saida.contains(segredo), "{segredo}: {saida}");
        }
        assert!(saida.contains("macOS") || saida.contains("macos"));
    }
}

#[test]
fn diagnose_funciona_mesmo_com_o_banco_quebrado() {
    let casa = Casa::nova();
    fs::write(casa.biblioteca().join("rookery.db"), [7; 9000]).unwrap();
    let (codigo, relato) = casa.json(&["diagnose"]);
    assert_eq!(codigo, 0);
    assert_eq!(relato["data"]["library"], Value::Null);
    assert_eq!(relato["data"]["problems"][0]["code"], "database_damaged");
}

#[test]
fn sample_nunca_escreve_por_cima_de_nada() {
    let casa = Casa::nova();
    let nova = casa.raiz.path().join("amostra");
    let destino = nova.to_str().unwrap();
    let (_, plano) = casa.json(&["sample", destino, "--items", "30", "--dry-run"]);
    assert_eq!(
        (&plano["data"]["applied"], nova.exists()),
        (&false.into(), false)
    );
    assert_eq!(casa.json(&["sample", destino, "--items", "30"]).0, 0);
    let (_, situacao) = casa.json(&["status", "--library", destino]);
    assert_eq!(situacao["data"]["items"], 30);
    assert_eq!(casa.json(&["check", "--library", destino]).0, 0);
    assert_eq!(casa.json(&["sample", destino]).0, 10);
    let da_pessoa = casa.biblioteca();
    assert_eq!(casa.json(&["sample", da_pessoa.to_str().unwrap()]).0, 10);
}

#[test]
fn sem_biblioteca_a_falha_diz_o_que_fazer() {
    let casa = Casa::nova();
    let saida = rookery(casa.raiz.path(), &["status", "--json"])
        .output()
        .unwrap();
    let (codigo, falha) = ler_json(&saida);
    assert_eq!((codigo, &falha["code"]), (3, &"library_not_found".into()));
    let vazia = casa.raiz.path().join("nada");
    let (codigo, _) = casa.json(&["status", "--library", vazia.to_str().unwrap()]);
    assert_eq!(codigo, 3);
    assert!(!vazia.exists());
}

#[test]
fn uso_errado_explica_sem_tocar_em_nada() {
    let casa = Casa::nova();
    for errado in [
        &["voar"][..],
        &["check", "--rapido"],
        &["check", "sobra"],
        &["backup"],
        &["sample", "/tmp/x", "--items", "muitos"],
        &["check", "--library"],
    ] {
        let saida = casa.rodar(errado);
        assert_eq!(saida.status.code(), Some(2), "{errado:?}");
        assert!(saida.stdout.is_empty(), "{errado:?}");
        assert_eq!(texto(&saida.stderr).lines().count(), 2, "{errado:?}");
    }
}

#[test]
fn toda_ajuda_tem_exemplo() {
    let casa = Casa::nova();
    let geral = texto(&casa.rodar(&["--help"]).stdout);
    for comando in [
        "check", "status", "repair", "rebuild", "backup", "restore", "diagnose", "sample",
    ] {
        assert!(geral.contains(comando), "{comando}");
        let ajuda = casa.rodar(&[comando, "--help"]);
        assert_eq!(ajuda.status.code(), Some(0));
        assert!(texto(&ajuda.stdout).contains(&format!("rookery {comando}")));
        assert!(texto(&ajuda.stdout).contains("Exemplos"));
    }
}
