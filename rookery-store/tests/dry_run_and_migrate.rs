mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use common::{abrir, arquivos, guardar_texto, imagem, pasta, texto};
use rookery_store::{Autor, Biblioteca, Efeito, Erro, Leitor, Quais, Regra, consertar, restaurar};
use rusqlite::Connection;

const VERSAO_1: &str = include_str!("../src/migrations/1.sql");

fn fotografia(pasta: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    arquivos(pasta)
        .into_iter()
        .filter(|caminho| {
            let nome = caminho.to_string_lossy();
            !nome.ends_with(".lock") && !nome.ends_with("-shm") && !nome.ends_with("-wal")
        })
        .map(|caminho| {
            (
                caminho.clone(),
                fs::read(caminho).expect("o teste prepara o que precisa"),
            )
        })
        .collect()
}

fn nomes(pasta: &Path) -> Vec<PathBuf> {
    fotografia(pasta).into_keys().collect()
}

fn simulada(raiz: &Path) -> Biblioteca {
    abrir(raiz).com_efeito(Efeito::Simular)
}

fn versao_1(raiz: &Path, nomes: &[&str]) {
    let conexao = Connection::open(raiz.join("rookery.db")).expect("o teste prepara o que precisa");
    if !conexao
        .table_exists(None, "versao")
        .expect("o teste prepara o que precisa")
    {
        conexao
            .execute_batch(VERSAO_1)
            .expect("o teste prepara o que precisa");
        conexao
            .execute("INSERT INTO versao VALUES (1, 1)", [])
            .expect("o teste prepara o que precisa");
        Connection::open(raiz.join("miniaturas.db"))
            .expect("o teste prepara o que precisa")
            .execute_batch(
                "CREATE TABLE miniatura (
                     impressao BLOB PRIMARY KEY NOT NULL,
                     dados BLOB NOT NULL
                 ) STRICT",
            )
            .expect("o teste prepara o que precisa");
    }
    for nome in nomes {
        let impressao = *blake3::hash(nome.as_bytes()).as_bytes();
        let escrita = blake3::hash(nome.as_bytes()).to_hex().to_string();
        let subpasta = raiz.join("originais").join(&escrita[..2]);
        fs::create_dir_all(&subpasta).expect("o teste prepara o que precisa");
        texto(&subpasta, &format!("{escrita}.txt"), nome);
        conexao
            .execute(
                "INSERT INTO conteudo VALUES (?1, 'txt', ?2, 0, 0, 0)",
                rusqlite::params![impressao, nome.len()],
            )
            .expect("o teste prepara o que precisa");
        conexao
            .execute(
                "INSERT INTO item (id, impressao, nome, origem, guardado_em)
                 VALUES (randomblob(16), ?1, ?2, 'antigo', 1)",
                rusqlite::params![impressao, nome],
            )
            .expect("o teste prepara o que precisa");
    }
}

fn versao(caminho: &Path) -> u32 {
    Connection::open(caminho)
        .expect("o teste prepara o que precisa")
        .query_row("SELECT atual FROM versao", [], |linha| linha.get(0))
        .expect("o teste prepara o que precisa")
}

#[test]
fn simular_a_copia_do_dia_nao_grava_nada() {
    let dentro = pasta();
    guardar_texto(&mut abrir(dentro.path()), "a.txt", "um");
    let biblioteca = simulada(dentro.path());
    let antes = nomes(dentro.path());
    biblioteca.copiar_o_dia().unwrap();
    assert_eq!(nomes(dentro.path()), antes);
}

#[test]
fn simular_as_miniaturas_diz_o_mesmo_numero_que_refazer() {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    biblioteca
        .guardar(&imagem(fora.path(), "boa.png", [1, 2, 3]))
        .unwrap();
    biblioteca
        .guardar(&texto(fora.path(), "quebrada.jpg", "não é imagem"))
        .unwrap();
    let plano = simulada(dentro.path())
        .refazer_miniaturas(Quais::Todas, &|_, _| {})
        .unwrap();
    let feito = biblioteca
        .refazer_miniaturas(Quais::Todas, &|_, _| {})
        .unwrap();
    assert_eq!(plano, feito);
}

#[test]
fn simular_guardar_diz_o_mesmo_quando_o_original_repetido_sumiu() {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    let item = biblioteca
        .guardar(&texto(fora.path(), "a.jpg", "a mesma foto"))
        .unwrap()
        .item();
    fs::remove_file(biblioteca.original(item).unwrap()).unwrap();
    let outra = texto(fora.path(), "a.jpeg", "a mesma foto");
    let plano = simulada(dentro.path()).guardar(&outra);
    let feito = biblioteca.guardar(&outra);
    assert_eq!(plano.is_ok(), feito.is_ok(), "{plano:?} {feito:?}");
}

#[test]
fn simular_restaurar_e_consertar_nao_cria_nem_muda_arquivo() {
    let (fora, dentro) = (pasta(), pasta());
    let copia = fora.path().join("copia");
    let mut biblioteca = abrir(dentro.path());
    guardar_texto(&mut biblioteca, "a.txt", "um");
    biblioteca.copiar_tudo(&copia, &|_, _| {}).unwrap();
    drop(biblioteca);
    texto(&dentro.path().join("originais"), "largado.txt", "perdido");
    let antes = fotografia(dentro.path());
    restaurar(dentro.path(), &copia, Efeito::Simular, &|_, _| {}).unwrap();
    consertar(
        dentro.path(),
        Autor::manutencao("teste"),
        Efeito::Simular,
        &|_, _| {},
    )
    .unwrap();
    assert!(fotografia(dentro.path()) == antes);
}

#[test]
fn simular_em_uma_biblioteca_antiga_nao_muda_o_formato() {
    let dentro = pasta();
    versao_1(dentro.path(), &["um"]);
    let resposta = Biblioteca::abrir(dentro.path(), Autor::manutencao("teste"))
        .map(|b| b.com_efeito(Efeito::Simular));
    drop(resposta);
    assert_eq!(versao(&dentro.path().join("rookery.db")), 1);
}

#[test]
fn versao_1_migra_guarda_a_copia_e_deixa_tudo_em_ordem() {
    let dentro = pasta();
    versao_1(dentro.path(), &["Pássaro azul", "gato"]);
    assert!(matches!(
        Leitor::abrir(dentro.path()).map(drop),
        Err(Erro::FormatoAntigo { biblioteca: 1 })
    ));
    let biblioteca = abrir(dentro.path());
    let leitor = biblioteca.leitor().unwrap();
    let achados = leitor
        .contar(&rookery_store::Consulta::default().com(Regra::Texto("passaro".into())))
        .unwrap();
    assert_eq!((leitor.quantos().unwrap(), achados), (2, 1));
    assert_eq!(versao(&dentro.path().join("copias/rookery-v1.db")), 1);
    drop((biblioteca, leitor));
    let exame =
        rookery_store::examinar(dentro.path(), rookery_store::Rigor::Completo, &|_, _| {}).unwrap();
    assert!(exame.tudo_bem(), "{:?}", exame.problemas);
}

#[test]
fn a_copia_antes_de_migrar_tem_o_que_a_biblioteca_tinha_na_hora() {
    let dentro = pasta();
    let banco = dentro.path().join("rookery.db");
    versao_1(dentro.path(), &["um"]);
    Connection::open(&banco)
        .unwrap()
        .execute_batch("CREATE TABLE app (atrapalha)")
        .unwrap();
    for _ in 0..3 {
        assert!(Biblioteca::abrir(dentro.path(), Autor::tela("teste")).is_err());
    }
    let copias = || common::arquivos(&dentro.path().join("copias"));
    assert_eq!(copias().len(), 1, "tentar de novo não repete a mesma cópia");
    assert_eq!(versao(&banco), 1);
    Connection::open(&banco)
        .unwrap()
        .execute_batch("DROP TABLE app")
        .unwrap();
    versao_1(dentro.path(), &["dois", "três"]);
    abrir(dentro.path());
    let mut guardados: Vec<u32> = copias()
        .iter()
        .map(|copia| {
            Connection::open(copia)
                .unwrap()
                .query_row("SELECT count(*) FROM item", [], |linha| linha.get(0))
                .unwrap()
        })
        .collect();
    guardados.sort_unstable();
    assert_eq!(guardados, [1, 3], "a cópia de cada tentativa fica");
}

#[test]
fn app_antigo_nao_grava_em_biblioteca_nova_demais_que_mudou_com_ele_aberto() {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "a.txt", "um");
    let origem = texto(fora.path(), "b.txt", "dois");
    Connection::open(dentro.path().join("rookery.db"))
        .unwrap()
        .execute_batch("UPDATE versao SET atual = 9, minima = 9")
        .unwrap();
    let antes = nomes(dentro.path());
    assert!(biblioteca.renomear(item, "x").is_err());
    assert!(biblioteca.desfazer().is_err());
    assert!(biblioteca.guardar_dado("a", b"b").is_err());
    assert!(
        biblioteca
            .esvaziar_lixeira(std::time::Duration::ZERO)
            .is_err()
    );
    assert!(biblioteca.refazer_busca().is_err());
    assert!(biblioteca.guardar(&origem).is_err());
    assert!(Biblioteca::abrir(dentro.path(), Autor::tela("teste")).is_err());
    assert_eq!(nomes(dentro.path()), antes);
}

#[test]
fn ler_continua_funcionando_quando_o_banco_de_miniaturas_foi_apagado() {
    let dentro = pasta();
    guardar_texto(&mut abrir(dentro.path()), "a.txt", "um");
    fs::remove_file(dentro.path().join("miniaturas.db")).unwrap();
    let resposta = Leitor::abrir(dentro.path()).map(|leitor| leitor.quantos().unwrap());
    assert!(matches!(resposta, Ok(1)), "{resposta:?}");
}
