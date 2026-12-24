mod common;

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use common::{abrir_como, guardar_texto, pasta, texto};
use rookery_store::{
    Autor, Biblioteca, Consulta, Efeito, Erro, ItemId, Leitor, Lugar, Problema, Rigor, consertar,
    examinar, restaurar,
};
use rusqlite::Connection;

const TEMPO: Duration = Duration::from_secs(8);
const PAPEL: &str = "ROOKERY_PAPEL";
const PASTA: &str = "ROOKERY_PASTA_DA_CORRIDA";

fn problemas(raiz: &Path) -> Vec<Problema> {
    examinar(raiz, Rigor::Completo, &|_, _| {})
        .expect("o teste prepara o que precisa")
        .problemas
}

fn todos(leitor: &Leitor) -> Vec<ItemId> {
    [Lugar::Biblioteca, Lugar::Lixeira]
        .into_iter()
        .flat_map(|lugar| {
            let consulta = Consulta {
                lugar,
                ..Consulta::default()
            };
            leitor
                .identificadores(&consulta)
                .expect("o teste prepara o que precisa")
        })
        .collect()
}

#[test]
fn guardar_apagar_esvaziar_e_copiar_ao_mesmo_tempo_nao_perde_nenhum_original() {
    let (fora, dentro, copias) = (pasta(), pasta(), pasta());
    let origens: Vec<PathBuf> = ["a.txt", "a.md", "b.txt", "c.txt", "c.jpg"]
        .iter()
        .map(|nome| texto(fora.path(), nome, &nome[..1].repeat(3_000)))
        .collect();
    let falhas = Mutex::new(Vec::<String>::new());
    let (guardados, recusados, limpezas, copiadas) = Default::default();
    let conta = |contador: &AtomicUsize| contador.fetch_add(1, Ordering::Relaxed);
    drop(abrir_como(dentro.path(), Autor::tela("primeiro")));
    let fim = Instant::now() + TEMPO;
    thread::scope(|linhas| {
        for app in 0..4 {
            let (origens, falhas, guardados, recusados) =
                (&origens, &falhas, &guardados, &recusados);
            let raiz = dentro.path();
            linhas.spawn(move || {
                let mut biblioteca = abrir_como(raiz, Autor::tela(format!("app {app}")));
                for numero in 0.. {
                    if Instant::now() > fim {
                        return;
                    }
                    match biblioteca.guardar(&origens[(numero + app) % origens.len()]) {
                        Ok(guardado) => {
                            conta(guardados);
                            let original = biblioteca.original(guardado.item());
                            if original.as_ref().is_ok_and(|original| !original.is_file()) {
                                falhas
                                    .lock()
                                    .unwrap()
                                    .push(format!("guardou e o arquivo não está lá: {original:?}"));
                            }
                            let _ = biblioteca.mandar_para_lixeira(&[guardado.item()]);
                        }
                        Err(Erro::OriginalSumiu) => {
                            conta(recusados);
                        }
                        Err(erro) => falhas.lock().unwrap().push(format!("guardar: {erro:?}")),
                    }
                }
            });
        }
        linhas.spawn(|| {
            let mut biblioteca = abrir_como(dentro.path(), Autor::tela("faxina"));
            while Instant::now() < fim {
                match biblioteca.esvaziar_lixeira(Duration::ZERO) {
                    Ok(_) => conta(&limpezas),
                    Err(erro) => {
                        falhas.lock().unwrap().push(format!("esvaziar: {erro:?}"));
                        0
                    }
                };
            }
        });
        linhas.spawn(|| {
            let biblioteca = abrir_como(dentro.path(), Autor::tela("cópia"));
            for numero in 0.. {
                if Instant::now() > fim {
                    return;
                }
                let destino = copias.path().join(numero.to_string());
                match biblioteca.copiar_tudo(&destino, &|_, _| {}) {
                    Ok(_) => conta(&copiadas),
                    Err(erro) => {
                        falhas.lock().unwrap().push(format!("copiar: {erro:?}"));
                        0
                    }
                };
            }
        });
    });
    println!(
        "{guardados:?} guardados, {recusados:?} recusados, {limpezas:?} limpezas, {copiadas:?} cópias"
    );
    let leitor = Leitor::abrir(dentro.path()).unwrap();
    for item in todos(&leitor) {
        assert!(leitor.original(item).unwrap().is_file());
    }
    let falhas = falhas.into_inner().unwrap();
    assert!(
        falhas.is_empty(),
        "{} falhas: {:?}",
        falhas.len(),
        &falhas[..falhas.len().min(5)]
    );
}

#[test]
fn consertar_no_meio_de_apps_que_abrem_e_fecham_nao_perde_nada() {
    let (fora, dentro) = (pasta(), pasta());
    guardar_texto(
        &mut abrir_como(dentro.path(), Autor::tela("primeiro")),
        "a.txt",
        "um",
    );
    let fim = Instant::now() + TEMPO;
    let guardados = Mutex::new(Vec::<ItemId>::new());
    let (consertos, ocupados) = (AtomicUsize::new(0), AtomicUsize::new(0));
    thread::scope(|linhas| {
        for app in 0..3 {
            let (raiz, fora, guardados) = (dentro.path(), fora.path(), &guardados);
            linhas.spawn(move || {
                for numero in 0.. {
                    if Instant::now() > fim {
                        return;
                    }
                    let nome = format!("{app}-{numero}.txt");
                    let origem = texto(fora, &nome, &nome.repeat(500));
                    let mut biblioteca = abrir_como(raiz, Autor::tela(format!("app {app}")));
                    let item = biblioteca.guardar(&origem).unwrap().item();
                    biblioteca.etiquetar(&[item], &["presente"]).unwrap();
                    guardados.lock().unwrap().push(item);
                    drop(biblioteca);
                    thread::sleep(Duration::from_millis(3));
                }
            });
        }
        linhas.spawn(|| {
            while Instant::now() < fim {
                texto(&dentro.path().join("originais"), "largado.txt", "largado");
                match consertar(
                    dentro.path(),
                    Autor::manutencao("rookery"),
                    Efeito::Gravar,
                    &|_, _| {},
                ) {
                    Ok(_) => consertos.fetch_add(1, Ordering::Relaxed),
                    Err(Erro::BibliotecaEmUso) => ocupados.fetch_add(1, Ordering::Relaxed),
                    Err(erro) => panic!("{erro:?}"),
                };
                thread::sleep(Duration::from_micros(200));
            }
        });
    });
    println!("{consertos:?} consertos, {ocupados:?} recusas");
    let leitor = Leitor::abrir(dentro.path()).unwrap();
    for item in guardados.into_inner().unwrap() {
        let ficha = leitor.ficha(item).unwrap();
        assert!(ficha.original.is_file());
        assert_eq!(ficha.etiquetas, ["presente"]);
    }
}

fn rodar_papel(raiz: &Path, papel: &str) {
    let banco = raiz.join("biblioteca");
    let copia = raiz.join("copia");
    match papel {
        "limpar" => {
            let mut biblioteca = abrir_como(&banco, Autor::tela("filho"));
            let mut numero = 0_u32;
            loop {
                let conteudo = format!("repetido {}", numero % 3).repeat(3_000);
                let origem = texto(raiz, "origem.txt", &conteudo);
                let item = biblioteca
                    .guardar(&origem)
                    .expect("o teste prepara o que precisa")
                    .item();
                let outro = biblioteca
                    .guardar(&origem)
                    .expect("o teste prepara o que precisa")
                    .item();
                let novo = texto(raiz, "novo.txt", &format!("versão {numero}").repeat(3_000));
                let novo =
                    Biblioteca::preparar(&banco, &novo).expect("o teste prepara o que precisa");
                biblioteca
                    .trocar_conteudo(outro, &novo)
                    .expect("o teste prepara o que precisa");
                biblioteca
                    .mandar_para_lixeira(&[item, outro])
                    .expect("o teste prepara o que precisa");
                if numero.is_multiple_of(2) {
                    biblioteca
                        .esvaziar_lixeira(Duration::ZERO)
                        .expect("o teste prepara o que precisa");
                }
                numero += 1;
            }
        }
        "consertar" => loop {
            for numero in 0..3 {
                texto(
                    &banco.join("originais"),
                    &format!("largado {numero}.txt"),
                    &format!("largado {numero}").repeat(2_000),
                );
            }
            let _ = consertar(
                &banco,
                Autor::manutencao("rookery"),
                Efeito::Gravar,
                &|_, _| {},
            );
        },
        "restaurar" => loop {
            let _ = restaurar(&banco, &copia, Efeito::Gravar, &|_, _| {});
        },
        outro => unreachable!("{outro}"),
    }
}

#[test]
fn filho_da_corrida() {
    if let (Some(raiz), Ok(papel)) = (env::var_os(PASTA), env::var(PAPEL)) {
        rodar_papel(Path::new(&raiz), &papel);
    }
}

fn derrubar(raiz: &Path, papel: &str, depois: Duration) {
    let mut filho = Command::new(env::current_exe().expect("o teste prepara o que precisa"))
        .args(["--exact", "filho_da_corrida", "--nocapture"])
        .env(PASTA, raiz)
        .env(PAPEL, papel)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("o teste prepara o que precisa");
    thread::sleep(depois);
    let _ = filho.kill();
    filho.wait().expect("o teste prepara o que precisa");
}

fn cair(papel: &str, quedas: u64) {
    let raiz = pasta();
    let banco = raiz.path().join("biblioteca");
    let mut biblioteca = abrir_como(&banco, Autor::tela("dono"));
    let fixos: Vec<ItemId> = (0..20)
        .map(|numero| guardar_texto(&mut biblioteca, "fixo.txt", &format!("fixo {numero}")))
        .collect();
    biblioteca
        .etiquetar(&fixos, &["fixo"])
        .expect("o teste prepara o que precisa");
    biblioteca
        .copiar_tudo(&raiz.path().join("copia"), &|_, _| {})
        .expect("o teste prepara o que precisa");
    drop(biblioteca);
    for queda in 0..quedas {
        derrubar(
            raiz.path(),
            papel,
            Duration::from_micros(9_000 + queda * 7_919 % 60_000),
        );
        let leitor = Leitor::abrir(&banco).expect("o teste prepara o que precisa");
        for item in &fixos {
            let ficha = leitor.ficha(*item).expect("o teste prepara o que precisa");
            assert!(ficha.original.is_file(), "queda {queda}");
            assert_eq!(ficha.etiquetas, ["fixo"], "queda {queda}");
        }
        for item in todos(&leitor) {
            assert!(
                leitor
                    .original(item)
                    .expect("o teste prepara o que precisa")
                    .is_file(),
                "queda {queda}"
            );
        }
        drop(leitor);
        let restam: Vec<Problema> = problemas(&banco)
            .into_iter()
            .filter(|problema| {
                !matches!(
                    problema,
                    Problema::ArquivoSemRegistro { .. }
                        | Problema::EntradaAbandonada { .. }
                        | Problema::MiniaturaSolta { .. }
                )
            })
            .collect();
        assert!(restam.is_empty(), "queda {queda}: {restam:?}");
    }
    consertar(
        &banco,
        Autor::manutencao("rookery"),
        Efeito::Gravar,
        &|_, _| {},
    )
    .expect("o teste prepara o que precisa");
    assert_eq!(problemas(&banco), []);
}

#[test]
fn cair_ao_trocar_apagar_e_esvaziar_nao_deixa_item_sem_original() {
    cair("limpar", 40);
}

#[test]
fn cair_durante_o_conserto_nao_estraga_a_biblioteca() {
    cair("consertar", 40);
}

#[test]
fn cair_ao_restaurar_deixa_o_banco_antigo_ou_o_novo() {
    cair("restaurar", 40);
}

#[test]
fn desfazer_pedido_duas_vezes_ao_mesmo_tempo_nao_prende_a_operacao() {
    let dentro = pasta();
    let mut tela = abrir_como(dentro.path(), Autor::tela("primeiro"));
    let mut terminal = abrir_como(dentro.path(), Autor::terminal("primeiro"));
    let item = guardar_texto(&mut tela, "a.txt", "um");
    let banco = Connection::open(dentro.path().join("rookery.db")).unwrap();
    let mut presas = 0;
    for numero in 0..400 {
        tela.renomear(item, &format!("nome {numero}")).unwrap();
        let operacao: i64 = banco
            .query_row("SELECT max(numero) FROM operacao", [], |linha| linha.get(0))
            .unwrap();
        thread::scope(|linhas| {
            linhas.spawn(|| tela.desfazer());
            linhas.spawn(|| terminal.desfazer());
        });
        let desfeita: i64 = banco
            .query_row(
                "SELECT desfeita FROM operacao WHERE numero = ?1",
                [operacao],
                |linha| linha.get(0),
            )
            .unwrap();
        presas += usize::from(desfeita == 2);
    }
    assert_eq!(presas, 0, "operações que não podem mais ser refeitas");
}
