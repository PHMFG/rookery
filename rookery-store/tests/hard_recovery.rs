mod common;

use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use common::{abrir, arquivos, guardar_texto, imagem, pasta, texto};
use rookery_store::{
    Autor, Biblioteca, Conserto, Efeito, Erro, ItemId, Leitor, Problema, Rigor, consertar, em_uso,
    examinar, restaurar,
};
use rusqlite::Connection;
use tempfile::TempDir;

fn conserto(raiz: &Path) -> Result<Conserto, Erro> {
    consertar(raiz, Autor::manutencao("teste"), Efeito::Gravar, &|_, _| {})
}

fn problemas(raiz: &Path) -> Vec<Problema> {
    examinar(raiz, Rigor::Completo, &|_, _| {})
        .expect("o teste prepara o que precisa")
        .problemas
}

fn estragar(caminho: &Path, conteudo: &str) {
    fs::set_permissions(caminho, Permissions::from_mode(0o644))
        .expect("o teste prepara o que precisa");
    fs::write(caminho, conteudo).expect("o teste prepara o que precisa");
}

fn organizada(raiz: &Path) -> ItemId {
    let mut biblioteca = abrir(raiz);
    let item = guardar_texto(&mut biblioteca, "a.txt", "um");
    biblioteca
        .etiquetar(&[item], &["céu"])
        .expect("o teste prepara o que precisa");
    item
}

#[test]
fn indice_da_busca_estragado_nao_faz_perder_a_organizacao() {
    let dentro = pasta();
    let item = organizada(dentro.path());
    Connection::open(dentro.path().join("rookery.db"))
        .unwrap()
        .execute_batch("UPDATE busca_data SET block = x'00112233' WHERE id > 10")
        .unwrap();
    let achado = problemas(dentro.path());
    let feito = conserto(dentro.path());
    let ficha = Leitor::abrir(dentro.path()).unwrap().ficha(item);
    assert!(
        ficha.as_ref().is_ok_and(|ficha| ficha.etiquetas == ["céu"]),
        "o exame disse {achado:?}, o conserto {feito:?}, e a ficha ficou {ficha:?}"
    );
}

#[test]
fn banco_vazio_nao_vira_uma_biblioteca_nova_ao_abrir() {
    let dentro = pasta();
    organizada(dentro.path());
    fs::write(dentro.path().join("rookery.db"), []).unwrap();
    let resposta = Biblioteca::abrir(dentro.path(), Autor::tela("teste"))
        .map(|biblioteca| biblioteca.leitor().unwrap().quantos().unwrap());
    assert!(resposta.is_err(), "abriu com {resposta:?} itens");
}

#[test]
fn banco_vazio_volta_da_copia_do_dia() {
    let dentro = pasta();
    let item = organizada(dentro.path());
    abrir(dentro.path()).copiar_o_dia().unwrap();
    fs::write(dentro.path().join("rookery.db"), []).unwrap();
    let achado = problemas(dentro.path());
    let feito = conserto(dentro.path());
    let ficha = Leitor::abrir(dentro.path()).unwrap().ficha(item);
    assert!(
        ficha.as_ref().is_ok_and(|ficha| ficha.etiquetas == ["céu"]),
        "o exame disse {achado:?}, o conserto {feito:?}, e a ficha ficou {ficha:?}"
    );
}

#[test]
fn banco_danificado_e_guardado_com_o_que_ainda_estava_no_diario() {
    let (dentro, fora) = (pasta(), pasta());
    let mut aberta = abrir(dentro.path());
    let item = guardar_texto(&mut aberta, "a.txt", "um");
    aberta.copiar_o_dia().unwrap();
    aberta.anotar(item, "nota escrita depois da cópia").unwrap();
    let queda = fora.path().join("queda");
    copiar_pasta(dentro.path(), &queda);
    let diario = fs::read(queda.join("rookery.db-wal")).unwrap();
    assert!(!diario.is_empty());
    fs::write(queda.join("rookery.db"), [3; 60_000]).unwrap();
    conserto(&queda).unwrap();
    let sobrou = arquivos(&queda.join("copias"))
        .into_iter()
        .any(|caminho| fs::read(caminho).unwrap() == diario);
    assert!(
        sobrou,
        "o diário com as últimas mudanças foi apagado sem cópia: {:?}",
        arquivos(&queda.join("copias"))
    );
}

fn banco_ilegivel(raiz: &Path) {
    fs::write(raiz.join("rookery.db"), [3; 60_000]).expect("o teste prepara o que precisa");
}

fn com_foto() -> TempDir {
    let (dentro, fora) = (pasta(), pasta());
    abrir(dentro.path())
        .guardar(&imagem(fora.path(), "foto.png", [10, 20, 200]))
        .expect("o teste prepara o que precisa");
    dentro
}

fn quantas_miniaturas(raiz: &Path) -> u32 {
    Connection::open(raiz.join("miniaturas.db"))
        .and_then(|conexao| {
            conexao.query_row("SELECT count(*) FROM miniatura", [], |linha| linha.get(0))
        })
        .expect("as miniaturas podem ser lidas")
}

#[test]
fn banco_e_miniaturas_danificados_juntos_se_consertam_de_uma_vez() {
    for (onde, bytes) in [("no cabeçalho", 0), ("no meio", 4_096)] {
        let dentro = com_foto();
        let raiz = dentro.path();
        banco_ilegivel(raiz);
        let miniaturas = raiz.join("miniaturas.db");
        let mut conteudo = fs::read(&miniaturas).unwrap();
        conteudo[bytes..].fill(9);
        fs::write(&miniaturas, conteudo).unwrap();
        let feito = conserto(raiz);
        assert!(feito.is_ok(), "{onde}: {feito:?}");
        assert_eq!(problemas(raiz), [], "{onde}");
        assert_eq!(quantas_miniaturas(raiz), 1, "{onde}");
    }
}

#[test]
fn conserto_do_banco_nao_refaz_miniaturas_inteiras() {
    let dentro = com_foto();
    let raiz = dentro.path();
    abrir(raiz).copiar_o_dia().unwrap();
    let marca = |sql: &str| {
        Connection::open(raiz.join("miniaturas.db"))
            .unwrap()
            .execute(sql, [])
            .unwrap()
    };
    marca("UPDATE miniatura SET dados = x'0102'");
    banco_ilegivel(raiz);
    conserto(raiz).unwrap();
    assert_eq!(marca("DELETE FROM miniatura WHERE dados = x'0102'"), 1);
}

fn copiar_pasta(de: &Path, para: &Path) {
    fs::create_dir_all(para).expect("o teste prepara o que precisa");
    for entrada in fs::read_dir(de).expect("o teste prepara o que precisa") {
        let origem = entrada.expect("o teste prepara o que precisa").path();
        let destino = para.join(origem.file_name().expect("o teste prepara o que precisa"));
        if origem.is_dir() {
            copiar_pasta(&origem, &destino);
        } else {
            fs::copy(&origem, &destino).expect("o teste prepara o que precisa");
        }
    }
}

#[test]
fn conserto_de_banco_danificado_que_falha_no_meio_nao_troca_o_banco() {
    let dentro = pasta();
    organizada(dentro.path());
    abrir(dentro.path()).copiar_o_dia().unwrap();
    let fechado = texto(&dentro.path().join("originais"), "fechado.txt", "fechado");
    fs::set_permissions(&fechado, Permissions::from_mode(0o000)).unwrap();
    let estragado = vec![3; 60_000];
    fs::write(dentro.path().join("rookery.db"), &estragado).unwrap();
    let resposta = conserto(dentro.path());
    let agora = fs::read(dentro.path().join("rookery.db")).unwrap();
    assert!(
        resposta.is_ok() || agora == estragado,
        "falhou com {resposta:?} e mesmo assim trocou o banco"
    );
}

#[test]
fn restaurar_troca_o_original_alterado_pelo_da_copia() {
    let (dentro, fora) = (pasta(), pasta());
    let copia = fora.path().join("copia");
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "a.txt", "conteúdo certo");
    let original = biblioteca.original(item).unwrap();
    biblioteca.copiar_tudo(&copia, &|_, _| {}).unwrap();
    drop(biblioteca);
    estragar(&original, "conteúdo ruim!");
    let resposta = restaurar(dentro.path(), &copia, Efeito::Gravar, &|_, _| {});
    assert_eq!(
        fs::read_to_string(original).unwrap(),
        "conteúdo certo",
        "{resposta:?} {:?}",
        problemas(dentro.path())
    );
}

#[test]
fn restaurar_a_partir_dela_mesma_nao_apaga_os_dados_dos_apps() {
    let dentro = pasta();
    organizada(dentro.path());
    let ajustes = abrir(dentro.path())
        .pasta_do_app()
        .unwrap()
        .join("ajustes.json");
    fs::write(&ajustes, "tudo o que o app sabe").unwrap();
    let resposta = restaurar(dentro.path(), dentro.path(), Efeito::Gravar, &|_, _| {});
    assert_eq!(
        fs::read_to_string(&ajustes).unwrap(),
        "tudo o que o app sabe",
        "{resposta:?}"
    );
}

#[test]
fn restaurar_que_falha_deixa_os_dados_dos_apps_como_estavam() {
    let (dentro, fora) = (pasta(), pasta());
    let copia = fora.path().join("copia");
    organizada(dentro.path());
    let biblioteca = abrir(dentro.path());
    let ajustes = biblioteca.pasta_do_app().unwrap().join("ajustes.json");
    fs::write(&ajustes, "antigo").unwrap();
    biblioteca.copiar_tudo(&copia, &|_, _| {}).unwrap();
    drop(biblioteca);
    fs::write(&ajustes, "novo").unwrap();
    let _ = fs::remove_dir_all(dentro.path().join("copias"));
    fs::write(dentro.path().join("copias"), "não é uma pasta").unwrap();
    let resposta = restaurar(dentro.path(), &copia, Efeito::Gravar, &|_, _| {});
    assert!(resposta.is_err());
    assert_eq!(
        fs::read_to_string(&ajustes).unwrap(),
        "novo",
        "{resposta:?}"
    );
}

#[test]
fn restaurar_guarda_tambem_os_dados_dos_apps_que_vai_substituir() {
    let (dentro, fora) = (pasta(), pasta());
    let copia = fora.path().join("copia");
    organizada(dentro.path());
    let biblioteca = abrir(dentro.path());
    let ajustes = biblioteca.pasta_do_app().unwrap().join("pagina.md");
    fs::write(&ajustes, "antigo").unwrap();
    biblioteca.copiar_tudo(&copia, &|_, _| {}).unwrap();
    drop(biblioteca);
    fs::write(&ajustes, "a página escrita depois da cópia").unwrap();
    restaurar(dentro.path(), &copia, Efeito::Gravar, &|_, _| {}).unwrap();
    let sobrou = arquivos(dentro.path())
        .into_iter()
        .any(|caminho| fs::read(caminho).unwrap() == "a página escrita depois da cópia".as_bytes());
    assert!(sobrou, "a página nova sumiu sem nenhuma cópia");
}

#[test]
fn restaurar_um_banco_do_dia_diz_quantos_originais_faltam() {
    let dentro = pasta();
    let item = organizada(dentro.path());
    let mut biblioteca = abrir(dentro.path());
    let dia = biblioteca.copiar_o_dia().unwrap().unwrap();
    biblioteca.mandar_para_lixeira(&[item]).unwrap();
    biblioteca.esvaziar_lixeira(Duration::ZERO).unwrap();
    drop(biblioteca);
    let copiado = restaurar(dentro.path(), &dia, Efeito::Gravar, &|_, _| {}).unwrap();
    assert_eq!(copiado.faltando, 1, "{copiado:?}");
}

#[test]
fn vigia_aberto_conta_como_biblioteca_em_uso() {
    let dentro = pasta();
    organizada(dentro.path());
    let leitor = Leitor::abrir(dentro.path()).unwrap();
    let vigia = leitor.vigia().unwrap();
    drop(leitor);
    assert!(em_uso(dentro.path()));
    drop(vigia);
}

#[test]
fn preparar_em_andamento_conta_como_biblioteca_em_uso() {
    let (dentro, fora) = (pasta(), pasta());
    organizada(dentro.path());
    let origem = fora.path().join("grande.bin");
    fs::write(&origem, vec![7; 60_000_000]).unwrap();
    let (raiz, origem) = (dentro.path(), &origem);
    let resposta = std::thread::scope(|linhas| {
        let importacao =
            linhas.spawn(move || (0..20).find_map(|_| Biblioteca::preparar(raiz, origem).err()));
        while !importacao.is_finished() {
            let _ = conserto(raiz);
        }
        importacao.join().unwrap()
    });
    assert!(resposta.is_none(), "{resposta:?}");
}

#[test]
fn copia_do_dia_pedida_por_dois_apps_ao_mesmo_tempo_da_certo_nos_dois() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    for numero in 0..200 {
        let item = guardar_texto(&mut biblioteca, "a.txt", &numero.to_string());
        biblioteca.anotar(item, &"texto ".repeat(2_000)).unwrap();
    }
    drop(biblioteca);
    let falhas: Vec<String> = (0..20)
        .flat_map(|_| {
            for copia in arquivos(&dentro.path().join("copias")) {
                fs::remove_file(copia).unwrap();
            }
            let apps = [abrir(dentro.path()), abrir(dentro.path())];
            std::thread::scope(|linhas| {
                apps.map(|app| linhas.spawn(move || app.copiar_o_dia().err()))
                    .map(|linha| linha.join().unwrap())
            })
        })
        .flatten()
        .map(|erro| erro.to_string())
        .collect();
    assert!(falhas.is_empty(), "{} de 40: {}", falhas.len(), falhas[0]);
}

#[test]
fn copia_do_dia_disputada_por_dois_apps_fica_inteira() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    for numero in 0..300 {
        let item = guardar_texto(&mut biblioteca, "a.txt", &numero.to_string());
        biblioteca.anotar(item, &"texto ".repeat(3_000)).unwrap();
    }
    drop(biblioteca);
    for rodada in 0..25 {
        for copia in arquivos(&dentro.path().join("copias")) {
            fs::remove_file(copia).unwrap();
        }
        let apps: Vec<_> = (0..3).map(|_| abrir(dentro.path())).collect();
        let respostas: Vec<_> = std::thread::scope(|linhas| {
            let tarefas: Vec<_> = apps
                .into_iter()
                .enumerate()
                .map(|(numero, app)| {
                    linhas.spawn(move || {
                        std::thread::sleep(Duration::from_micros(700 * numero as u64 * rodada));
                        app.copiar_o_dia()
                    })
                })
                .collect();
            tarefas
                .into_iter()
                .map(|tarefa| tarefa.join().unwrap())
                .collect()
        });
        for copia in respostas.iter().flatten().flatten() {
            let conexao = Connection::open(copia).unwrap();
            let inteira: Result<String, _> =
                conexao.query_row("PRAGMA integrity_check(1)", [], |linha| linha.get(0));
            let itens: Result<u32, _> =
                conexao.query_row("SELECT count(*) FROM item", [], |linha| linha.get(0));
            assert!(
                inteira.as_deref() == Ok("ok") && itens == Ok(300),
                "rodada {rodada}: {inteira:?} {itens:?} {respostas:?}"
            );
        }
    }
}

#[test]
fn quem_acompanha_as_mudancas_percebe_que_a_biblioteca_foi_restaurada() {
    let dentro = pasta();
    let item = organizada(dentro.path());
    let mut biblioteca = abrir(dentro.path());
    let dia = biblioteca.copiar_o_dia().unwrap().unwrap();
    for numero in 0..5 {
        biblioteca
            .renomear(item, &format!("nome {numero}"))
            .unwrap();
    }
    let visto = biblioteca.leitor().unwrap().ultima_mudanca().unwrap();
    drop(biblioteca);
    restaurar(dentro.path(), &dia, Efeito::Gravar, &|_, _| {}).unwrap();
    let mut biblioteca = abrir(dentro.path());
    biblioteca
        .renomear(item, "nome depois de restaurar")
        .unwrap();
    let mudancas = biblioteca.leitor().unwrap().mudancas_desde(visto).unwrap();
    assert!(
        !mudancas.is_empty(),
        "o app nunca fica sabendo do nome novo"
    );
}

#[test]
fn copia_inteira_que_falhou_no_meio_pode_ser_pedida_de_novo() {
    let (dentro, fora) = (pasta(), pasta());
    let copia = fora.path().join("copia");
    let mut biblioteca = abrir(dentro.path());
    guardar_texto(&mut biblioteca, "a.txt", "um");
    let item = guardar_texto(&mut biblioteca, "b.txt", "dois");
    let original = biblioteca.original(item).unwrap();
    fs::set_permissions(&original, Permissions::from_mode(0o000)).unwrap();
    let primeira = biblioteca.copiar_tudo(&copia, &|_, _| {});
    assert!(primeira.is_err());
    fs::set_permissions(&original, Permissions::from_mode(0o444)).unwrap();
    let segunda = biblioteca.copiar_tudo(&copia, &|_, _| {});
    assert!(segunda.is_ok(), "{primeira:?}\n{segunda:?}");
}

#[test]
fn copia_inteira_pela_metade_nao_se_passa_por_completa() {
    let (dentro, fora) = (pasta(), pasta());
    let copia = fora.path().join("copia");
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "b.txt", "dois");
    let original = biblioteca.original(item).unwrap();
    fs::set_permissions(&original, Permissions::from_mode(0o000)).unwrap();
    assert!(biblioteca.copiar_tudo(&copia, &|_, _| {}).is_err());
    let resposta = Leitor::abrir(&copia).map(|leitor| leitor.quantos().unwrap());
    assert!(resposta.is_err(), "abriu com {resposta:?} itens");
}

#[test]
fn restaurar_funciona_quando_o_banco_atual_esta_danificado() {
    let (dentro, fora) = (pasta(), pasta());
    let copia = fora.path().join("copia");
    let mut biblioteca = abrir(dentro.path());
    for numero in 0..60 {
        guardar_texto(&mut biblioteca, "a.txt", &format!("conteúdo {numero}"));
    }
    biblioteca.copiar_tudo(&copia, &|_, _| {}).unwrap();
    drop(biblioteca);
    let banco = dentro.path().join("rookery.db");
    let mut dados = fs::read(&banco).unwrap();
    for byte in dados.iter_mut().skip(4096) {
        *byte = 7;
    }
    fs::write(&banco, dados).unwrap();
    let resposta = restaurar(dentro.path(), &copia, Efeito::Gravar, &|_, _| {});
    let itens = Leitor::abrir(dentro.path()).and_then(|leitor| leitor.quantos());
    assert!(
        resposta.is_ok() && matches!(itens, Ok(60)),
        "{resposta:?}, {itens:?}"
    );
}

#[test]
fn banco_ocupado_por_outro_programa_nao_e_dado_como_danificado() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    biblioteca.copiar_o_dia().unwrap();
    let item = guardar_texto(&mut biblioteca, "depois da cópia.txt", "novo");
    drop(biblioteca);
    let outro_programa = Connection::open(dentro.path().join("rookery.db")).unwrap();
    outro_programa
        .execute_batch("PRAGMA locking_mode = EXCLUSIVE; BEGIN IMMEDIATE;")
        .unwrap();
    let resposta = consertar(
        dentro.path(),
        Autor::manutencao("teste"),
        Efeito::Gravar,
        &|_, _| {},
    );
    let _ = outro_programa.execute_batch("ROLLBACK");
    drop(outro_programa);
    let ficha = Leitor::abrir(dentro.path()).and_then(|leitor| leitor.ficha(item));
    assert!(
        ficha
            .as_ref()
            .is_ok_and(|ficha| ficha.nome == "depois da cópia.txt"),
        "{resposta:?}\n{ficha:?}"
    );
}

fn sem_ler<T>(caminho: &Path, fazer: impl FnOnce() -> T) -> T {
    let antes = fs::metadata(caminho)
        .expect("o teste prepara o que precisa")
        .permissions();
    fs::set_permissions(caminho, Permissions::from_mode(0o000))
        .expect("o teste prepara o que precisa");
    let resposta = fazer();
    fs::set_permissions(caminho, antes).expect("o teste prepara o que precisa");
    resposta
}

fn com_outro_programa_usando<T>(caminho: &Path, fazer: impl FnOnce() -> T) -> T {
    let outro_programa = Connection::open(caminho).expect("o teste prepara o que precisa");
    outro_programa
        .execute_batch(
            "PRAGMA locking_mode = EXCLUSIVE; BEGIN EXCLUSIVE;
             UPDATE miniatura SET dados = dados; COMMIT;",
        )
        .expect("o teste prepara o que precisa");
    let resposta = fazer();
    drop(outro_programa);
    resposta
}

fn guardados(raiz: &Path) -> Vec<PathBuf> {
    let mut copias = arquivos(&raiz.join("copias"));
    copias.sort();
    copias
}

#[test]
fn miniaturas_que_nao_podem_ser_lidas_agora_nao_sao_danificadas() {
    for banco_ruim in [true, false] {
        let dentro = com_foto();
        let raiz = dentro.path();
        abrir(raiz).copiar_o_dia().unwrap();
        if banco_ruim {
            banco_ilegivel(raiz);
        }
        let miniaturas = raiz.join("miniaturas.db");
        let banco = fs::read(raiz.join("rookery.db")).unwrap();
        let copias = guardados(raiz);
        let ocupado = com_outro_programa_usando(&miniaturas, || conserto(raiz).map(drop));
        assert!(matches!(ocupado, Err(Erro::BibliotecaEmUso)), "{ocupado:?}");
        let proibido = sem_ler(&miniaturas, || conserto(raiz).map(drop));
        assert!(
            matches!(proibido, Err(Erro::Arquivo { .. })),
            "{proibido:?}"
        );
        assert_eq!(quantas_miniaturas(raiz), 1);
        assert!(fs::read(raiz.join("rookery.db")).unwrap() == banco);
        assert_eq!(guardados(raiz), copias);
        if !banco_ruim {
            let exame = || examinar(raiz, Rigor::Completo, &|_, _| {}).map(drop);
            assert!(sem_ler(&miniaturas, exame).is_err());
        }
        conserto(raiz).unwrap();
        assert_eq!(problemas(raiz), []);
    }
}

#[test]
fn abrir_nao_apaga_miniaturas_que_nao_podem_ser_lidas_agora() {
    let dentro = com_foto();
    let raiz = dentro.path().to_path_buf();
    let miniaturas = raiz.join("miniaturas.db");
    let entrar = || Biblioteca::abrir(&raiz, Autor::tela("teste")).map(drop);
    let proibido = sem_ler(&miniaturas, entrar);
    assert!(
        matches!(proibido, Err(Erro::Arquivo { .. })),
        "{proibido:?}"
    );
    assert_eq!(quantas_miniaturas(&raiz), 1);

    let (avisar, pronto) = mpsc::channel();
    let outro_programa = thread::spawn(move || {
        com_outro_programa_usando(&miniaturas, || {
            avisar.send(()).unwrap();
            thread::sleep(Duration::from_secs(6));
        });
    });
    pronto.recv().unwrap();
    let ocupado = entrar();
    outro_programa.join().unwrap();
    assert!(ocupado.is_ok(), "{ocupado:?}");
    assert_eq!(quantas_miniaturas(&raiz), 1);
}

#[test]
fn miniaturas_danificadas_ficam_de_lado_quando_falta_um_original() {
    for (falta, esperadas) in [(true, 1), (false, 0)] {
        let dentro = com_foto();
        let raiz = dentro.path();
        if falta {
            fs::remove_dir_all(raiz.join("originais")).unwrap();
        }
        let estragadas = vec![9; 20_000];
        fs::write(raiz.join("miniaturas.db"), &estragadas).unwrap();
        conserto(raiz).unwrap();
        let de_lado = guardados(raiz)
            .iter()
            .filter(|copia| fs::read(copia).unwrap() == estragadas)
            .count();
        assert_eq!(de_lado, esperadas, "falta um original: {falta}");
    }
}

#[test]
fn copia_que_nao_pode_ser_lida_agora_para_o_conserto() {
    let dentro = com_foto();
    let raiz = dentro.path();
    let copia = abrir(raiz).copiar_o_dia().unwrap().unwrap();
    banco_ilegivel(raiz);
    let resposta = sem_ler(&copia, || conserto(raiz).map(drop));
    assert!(
        matches!(resposta, Err(Erro::Arquivo { .. })),
        "{resposta:?}"
    );
    assert_eq!(guardados(raiz), [copia]);
    assert_eq!(conserto(raiz).unwrap().exame.problemas.len(), 1);
}
