mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, UNIX_EPOCH};

use common::{abrir, arquivos, guardar_texto, pasta, texto};
use rookery_store::{
    Autor, Biblioteca, Conserto, Efeito, Erro, Exame, Leitor, Problema, Rigor, Volta, consertar,
    examinar, restaurar,
};
use rusqlite::Connection;
use tempfile::TempDir;

const SINAIS: [&str; 4] = ["arquivo", "copia", "documento", "miniaturas"];

fn exame(raiz: &Path) -> Result<Exame, Erro> {
    examinar(raiz, Rigor::Completo, &|_, _| {})
}

fn conserto(raiz: &Path) -> Conserto {
    consertar(raiz, Autor::manutencao("teste"), Efeito::Gravar, &|_, _| {})
        .expect("o conserto termina")
}

fn esvaziar(raiz: &Path) {
    fs::write(raiz.join("rookery.db"), []).expect("o teste prepara o que precisa");
    fs::write(raiz.join("rookery.db-wal"), [7; 4_000]).expect("o teste prepara o que precisa");
}

fn apagar(raiz: &Path) {
    fs::remove_file(raiz.join("rookery.db")).expect("o teste prepara o que precisa");
}

fn so_com(sinal: &str) -> TempDir {
    let dentro = pasta();
    let raiz = dentro.path();
    let mut biblioteca = abrir(raiz);
    biblioteca
        .criar_pasta("Viagem", None)
        .expect("o teste prepara o que precisa");
    match sinal {
        "arquivo" => {
            guardar_texto(&mut biblioteca, "a.txt", "um");
        }
        "copia" => {
            biblioteca
                .copiar_o_dia()
                .expect("o teste prepara o que precisa");
        }
        "documento" => {
            let do_app = biblioteca
                .pasta_do_app()
                .expect("o teste prepara o que precisa");
            texto(&do_app, "pagina.md", "texto");
        }
        _ => {}
    }
    drop(biblioteca);
    if sinal != "miniaturas" {
        fs::remove_file(raiz.join("miniaturas.db")).expect("o teste prepara o que precisa");
    }
    dentro
}

fn retrato(raiz: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut lista: Vec<_> = arquivos(raiz)
        .into_iter()
        .map(|caminho| {
            let conteudo = fs::read(&caminho).expect("o teste prepara o que precisa");
            (caminho, conteudo)
        })
        .collect();
    lista.sort();
    lista
}

#[test]
fn sem_o_banco_nada_abre_nem_escreve_e_o_exame_acusa() {
    let mut falhas = Vec::new();
    for (modo, perder) in [("vazio", esvaziar as fn(&Path)), ("apagado", apagar)] {
        for sinal in SINAIS {
            let dentro = so_com(sinal);
            let raiz = dentro.path();
            perder(raiz);
            let antes = retrato(raiz);
            let autor = || Autor::tela("teste");
            let respostas = [
                ("abrir", Biblioteca::abrir(raiz, autor()).err()),
                (
                    "abrir_ou_criar",
                    Biblioteca::abrir_ou_criar(raiz, autor()).err(),
                ),
                ("leitor", Leitor::abrir(raiz).err()),
            ];
            for (quem, resposta) in respostas {
                if !matches!(resposta, Some(Erro::BancoPerdido { .. })) {
                    falhas.push(format!("{quem}, {modo}, {sinal}: {resposta:?}"));
                }
            }
            let achado = exame(raiz).map(|exame| exame.problemas);
            if !matches!(achado.as_deref(), Ok([Problema::BancoDanificado])) {
                falhas.push(format!("exame, {modo}, {sinal}: {achado:?}"));
            }
            if retrato(raiz) != antes {
                falhas.push(format!("escreveu, {modo}, {sinal}"));
            }
        }
    }
    assert!(falhas.is_empty(), "{falhas:#?}");
}

#[test]
fn banco_ilegivel_nao_abre_e_o_diario_continua_no_lugar() {
    let (dentro, queda) = (pasta(), pasta());
    let raiz = queda.path();
    let mut biblioteca = abrir(dentro.path());
    guardar_texto(&mut biblioteca, "a.txt", "um");
    for nome in ["rookery.db-wal", "miniaturas.db"] {
        fs::copy(dentro.path().join(nome), raiz.join(nome)).unwrap();
    }
    fs::write(raiz.join("rookery.db"), [3; 60_000]).unwrap();
    let antes = retrato(raiz);
    let autor = || Autor::tela("teste");
    let abertos = [
        ("leitor", Leitor::abrir(raiz).is_ok()),
        ("abrir", Biblioteca::abrir(raiz, autor()).is_ok()),
        (
            "abrir_ou_criar",
            Biblioteca::abrir_ou_criar(raiz, autor()).is_ok(),
        ),
        ("exame", exame(raiz).unwrap().tudo_bem()),
    ];
    assert!(abertos.iter().all(|(_, abriu)| !abriu), "{abertos:?}");
    let depois = retrato(raiz);
    for original in &antes {
        assert!(depois.contains(original), "mudou {}", original.0.display());
    }
}

#[test]
fn banco_apagado_volta_da_copia_ou_dos_arquivos() {
    for (sinal, esperada) in [("copia", "Viagem"), ("arquivo", "Recuperados")] {
        let dentro = so_com(sinal);
        apagar(dentro.path());
        let feito = conserto(dentro.path());
        assert_eq!(feito.copia, None, "não havia banco para guardar");
        let pastas = Leitor::abrir(dentro.path()).unwrap().pastas().unwrap();
        assert_eq!(pastas[0].nome, esperada);
        assert!(exame(dentro.path()).unwrap().tudo_bem());
    }
}

#[test]
fn pasta_que_nunca_foi_biblioteca_nao_vira_uma_perdida() {
    let alheia = pasta();
    let raiz = alheia.path();
    fs::create_dir(raiz.join("originais")).unwrap();
    texto(&raiz.join("originais"), "casamento.txt", "importante");
    let antes = retrato(raiz);
    let autor = || Autor::tela("teste");
    assert!(matches!(
        Biblioteca::abrir(raiz, autor()),
        Err(Erro::BibliotecaNaoEncontrada { .. })
    ));
    assert!(matches!(
        Biblioteca::abrir_ou_criar(raiz, autor()),
        Err(Erro::PastaOcupada { .. })
    ));
    assert!(matches!(
        exame(raiz),
        Err(Erro::BibliotecaNaoEncontrada { .. })
    ));
    let manutencao = Autor::manutencao("teste");
    assert!(matches!(
        consertar(raiz, manutencao, Efeito::Gravar, &|_, _| {}),
        Err(Erro::BibliotecaNaoEncontrada { .. })
    ));
    assert_eq!(retrato(raiz), antes);
}

fn guardar_a_copia_do_dia(biblioteca: &Biblioteca, dia: &str) -> PathBuf {
    let feita = biblioteca
        .copiar_o_dia()
        .expect("o teste prepara o que precisa")
        .expect("ainda não havia cópia de hoje");
    let destino = feita.with_file_name(format!("dia-{dia}.db"));
    fs::rename(feita, &destino).expect("o teste prepara o que precisa");
    destino
}

fn recomecada_vazia() -> (TempDir, PathBuf) {
    let (dentro, nova) = (so_com("nenhum"), pasta());
    let copia = guardar_a_copia_do_dia(&abrir(dentro.path()), "2026-11-30");
    drop(abrir(nova.path()));
    fs::copy(
        nova.path().join("rookery.db"),
        dentro.path().join("rookery.db"),
    )
    .expect("o teste prepara o que precisa");
    (dentro, copia)
}

#[test]
fn copia_diaria_de_um_banco_novo_nao_apaga_as_da_biblioteca_antiga() {
    let (dentro, antiga) = recomecada_vazia();
    let biblioteca = abrir(dentro.path());
    for dia in 1..=9 {
        guardar_a_copia_do_dia(&biblioteca, &format!("2026-12-0{dia}"));
    }
    biblioteca.copiar_o_dia().unwrap();
    assert!(antiga.is_file(), "a cópia com a organização foi apagada");
    let do_banco_novo = arquivos(&dentro.path().join("copias")).len() - 1;
    assert_eq!(do_banco_novo, 7);
}

#[test]
fn exame_avisa_que_a_biblioteca_recomecou_vazia_e_o_conserto_traz_a_antiga() {
    let (dentro, antiga) = recomecada_vazia();
    let raiz = dentro.path();
    abrir(raiz).copiar_o_dia().unwrap();
    let achados = exame(raiz).unwrap().problemas;
    let [Problema::RecomecouVazia { copia }] = &achados[..] else {
        panic!("{achados:?}");
    };
    assert_eq!((&copia.caminho, copia.itens), (&antiga, 0));
    let feito = conserto(raiz);
    assert_eq!(feito.volta, Some(Volta::Copia(copia.clone())));
    assert!(
        feito.copia.unwrap().is_file(),
        "o banco vazio fica guardado"
    );
    assert!(exame(raiz).unwrap().tudo_bem());
    let pastas = Leitor::abrir(raiz).unwrap().pastas().unwrap();
    assert_eq!(pastas[0].nome, "Viagem");
}

#[test]
fn esvaziar_de_proposito_ou_recomecar_com_coisas_novas_nao_e_aviso() {
    let esvaziada = so_com("nenhum");
    let mut biblioteca = abrir(esvaziada.path());
    guardar_a_copia_do_dia(&biblioteca, "2026-11-30");
    let viagem = biblioteca.leitor().unwrap().pastas().unwrap()[0].id;
    biblioteca.apagar_pasta(viagem).unwrap();
    drop(biblioteca);
    assert!(exame(esvaziada.path()).unwrap().tudo_bem());

    let (dentro, _) = recomecada_vazia();
    abrir(dentro.path()).criar_pasta("Nova", None).unwrap();
    assert!(exame(dentro.path()).unwrap().tudo_bem());
}

#[test]
fn copia_inteira_volta_para_uma_biblioteca_sem_banco() {
    let (dentro, fora) = (so_com("arquivo"), pasta());
    let copia = fora.path().join("copia");
    abrir(dentro.path())
        .copiar_tudo(&copia, &|_, _| {})
        .unwrap();
    apagar(dentro.path());
    restaurar(dentro.path(), &copia, Efeito::Gravar, &|_, _| {}).unwrap();
    let leitor = Leitor::abrir(dentro.path()).unwrap();
    assert_eq!(leitor.quantos().unwrap(), 1);
    assert_eq!(leitor.pastas().unwrap()[0].nome, "Viagem");
}

#[test]
fn copia_de_outra_biblioteca_e_achada_mesmo_com_coisas_novas_no_banco() {
    let (dentro, antiga) = recomecada_vazia();
    let mut biblioteca = abrir(dentro.path());
    guardar_texto(&mut biblioteca, "novo.txt", "novo");
    guardar_a_copia_do_dia(&biblioteca, "2026-12-01");
    let leitor = biblioteca.leitor().unwrap();
    let achada = leitor.copia_de_outra_biblioteca().unwrap().unwrap();
    assert_eq!((achada.caminho, achada.itens), (antiga.clone(), 0));

    let feita_em = fs::metadata(&antiga).unwrap().modified().unwrap();
    let desde = feita_em.duration_since(UNIX_EPOCH).unwrap();
    assert_eq!(u128::try_from(achada.feita_em).unwrap(), desde.as_millis());

    fs::write(&antiga, [3; 60_000]).unwrap();
    assert_eq!(leitor.copia_de_outra_biblioteca().unwrap(), None);
}

fn nomes_das_pastas(raiz: &Path) -> Vec<String> {
    let pastas = Leitor::abrir(raiz).and_then(|leitor| leitor.pastas());
    let pastas = pastas.expect("a biblioteca abre");
    pastas.into_iter().map(|pasta| pasta.nome).collect()
}

#[test]
fn conserto_pula_as_copias_vazias_e_volta_a_que_tem_conteudo() {
    let (com_copia_do_vazio, boa) = recomecada_vazia();
    abrir(com_copia_do_vazio.path()).copiar_o_dia().unwrap();
    let (ja_consertada, outra_boa) = recomecada_vazia();
    conserto(ja_consertada.path());
    for (perdida, boa) in [(com_copia_do_vazio, boa), (ja_consertada, outra_boa)] {
        esvaziar(perdida.path());
        let volta = conserto(perdida.path()).volta;
        let Some(Volta::Copia(copia)) = volta else {
            panic!("{volta:?}");
        };
        assert_eq!(copia.caminho, boa);
        assert_eq!(nomes_das_pastas(perdida.path()), ["Viagem"]);
        assert!(exame(perdida.path()).unwrap().tudo_bem());
    }
}

#[test]
fn conserto_sem_copia_com_conteudo_diz_que_a_organizacao_nao_voltou() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let vazia = biblioteca.copiar_o_dia().unwrap().unwrap();
    guardar_texto(&mut biblioteca, "a.txt", "um");
    drop(biblioteca);
    apagar(dentro.path());
    let feito = conserto(dentro.path());
    assert_eq!(feito.volta, Some(Volta::CopiaVazia(vazia)));
    assert_eq!(nomes_das_pastas(dentro.path()), ["Recuperados"]);

    let sem_copia = so_com("arquivo");
    apagar(sem_copia.path());
    assert_eq!(conserto(sem_copia.path()).volta, Some(Volta::BancoNovo));
}

#[test]
fn dado_de_app_e_conteudo_no_banco_e_na_copia() {
    let (dentro, _) = recomecada_vazia();
    let mut biblioteca = abrir(dentro.path());
    biblioteca.guardar_dado("paginas", b"escrito hoje").unwrap();
    drop(biblioteca);
    assert!(exame(dentro.path()).unwrap().tudo_bem());

    let (antiga, nova) = (pasta(), pasta());
    let mut biblioteca = abrir(antiga.path());
    biblioteca.guardar_dado("paginas", b"antigo").unwrap();
    biblioteca.copiar_o_dia().unwrap();
    drop((biblioteca, abrir(nova.path())));
    let banco = |raiz: &TempDir| raiz.path().join("rookery.db");
    fs::copy(banco(&nova), banco(&antiga)).unwrap();
    assert!(!exame(antiga.path()).unwrap().tudo_bem());
}

#[test]
fn copia_diaria_guarda_a_ultima_com_conteudo_quando_as_novas_sao_vazias() {
    let dentro = so_com("nenhum");
    let mut biblioteca = abrir(dentro.path());
    let cheia = guardar_a_copia_do_dia(&biblioteca, "2026-11-30");
    let viagem = biblioteca.leitor().unwrap().pastas().unwrap()[0].id;
    biblioteca.apagar_pasta(viagem).unwrap();
    drop(biblioteca);
    let banco = Connection::open(dentro.path().join("rookery.db")).unwrap();
    banco.execute("DELETE FROM pasta", []).unwrap();
    let biblioteca = abrir(dentro.path());
    for dia in 1..=9 {
        guardar_a_copia_do_dia(&biblioteca, &format!("2026-12-0{dia}"));
    }
    biblioteca.copiar_o_dia().unwrap();
    assert!(cheia.is_file(), "a última cópia com conteúdo foi apagada");
    assert_eq!(arquivos(&dentro.path().join("copias")).len(), 8);
}

#[test]
fn banco_ocupado_por_alguns_segundos_abre_quando_o_outro_solta() {
    let dentro = so_com("arquivo");
    let caminho = dentro.path().join("rookery.db");
    let (avisar, pronto) = mpsc::channel();
    let outro_programa = thread::spawn(move || {
        let conexao = Connection::open(caminho).unwrap();
        conexao
            .execute_batch(
                "PRAGMA locking_mode = EXCLUSIVE; BEGIN IMMEDIATE;
                 CREATE TABLE passageira (a); ROLLBACK; BEGIN EXCLUSIVE;",
            )
            .unwrap();
        avisar.send(()).unwrap();
        thread::sleep(Duration::from_secs(4));
    });
    pronto.recv().unwrap();
    let resposta = Biblioteca::abrir(dentro.path(), Autor::tela("teste")).map(drop);
    outro_programa.join().unwrap();
    assert!(resposta.is_ok(), "{resposta:?}");
}

#[test]
fn restaurar_guarda_o_banco_ilegivel_e_o_diario_como_estavam() {
    let (antiga, dentro, fora) = (so_com("arquivo"), pasta(), pasta());
    let (raiz, copia) = (dentro.path(), fora.path().join("copia"));
    let mut biblioteca = abrir(antiga.path());
    biblioteca.copiar_tudo(&copia, &|_, _| {}).unwrap();
    guardar_texto(&mut biblioteca, "b.txt", "dois");
    for nome in ["rookery.db-wal", "miniaturas.db"] {
        fs::copy(antiga.path().join(nome), raiz.join(nome)).unwrap();
    }
    let diario = fs::read(raiz.join("rookery.db-wal")).unwrap();
    let ilegivel = vec![3; 60_000];
    fs::write(raiz.join("rookery.db"), &ilegivel).unwrap();
    restaurar(raiz, &copia, Efeito::Gravar, &|_, _| {}).unwrap();
    let guardados: Vec<Vec<u8>> = arquivos(&raiz.join("copias"))
        .iter()
        .map(|caminho| fs::read(caminho).unwrap())
        .collect();
    assert!(guardados.contains(&ilegivel), "o banco não ficou guardado");
    assert!(guardados.contains(&diario), "o diário não ficou guardado");
}
