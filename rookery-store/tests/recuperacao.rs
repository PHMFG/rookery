mod comum;

use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::time::Duration;

use comum::{abrir, arquivos, guardar_texto, imagem, pasta, texto};
use rookery_store::{
    Ajustes, Autor, Biblioteca, Conserto, Efeito, Erro, Exame, ItemId, Leitor, PRAZO_DA_LIXEIRA,
    Problema, Quais, Regra, Rigor, Situacao, consertar, examinar, restaurar,
};
use rusqlite::Connection;
use tempfile::TempDir;

fn exame(pasta: &Path) -> Exame {
    examinar(pasta, Rigor::Completo, &|_, _| {}).expect("o teste prepara o que precisa")
}

fn conserto(pasta: &Path, efeito: Efeito) -> Conserto {
    consertar(pasta, Autor::manutencao("teste"), efeito, &|_, _| {})
        .expect("o teste prepara o que precisa")
}

fn banco(pasta: &Path) -> Connection {
    Connection::open(pasta.join("rookery.db")).expect("o teste prepara o que precisa")
}

fn liberar(caminho: &Path) {
    let mut permissoes = fs::metadata(caminho)
        .expect("o teste prepara o que precisa")
        .permissions();
    #[expect(
        clippy::permissions_set_readonly_false,
        reason = "o teste estraga um arquivo de propósito"
    )]
    permissoes.set_readonly(false);
    fs::set_permissions(caminho, permissoes).expect("o teste prepara o que precisa");
}

struct Cena {
    pasta: TempDir,
    foto: ItemId,
    nota: ItemId,
    original_da_foto: PathBuf,
    original_da_nota: PathBuf,
}

fn cena() -> Cena {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    let foto = biblioteca
        .guardar(&imagem(fora.path(), "foto.png", [10, 20, 200]))
        .expect("o teste prepara o que precisa")
        .item();
    let nota = guardar_texto(&mut biblioteca, "nota.txt", "um dois três");
    biblioteca
        .etiquetar(&[foto], &["céu"])
        .expect("o teste prepara o que precisa");
    Cena {
        original_da_foto: biblioteca
            .original(foto)
            .expect("o teste prepara o que precisa"),
        original_da_nota: biblioteca
            .original(nota)
            .expect("o teste prepara o que precisa"),
        pasta: dentro,
        foto,
        nota,
    }
}

#[test]
fn biblioteca_sadia_passa_e_conferir_nao_muda_nada() {
    let cena = cena();
    let fotografia = |pasta: &Path| {
        let mut lista: Vec<_> = arquivos(pasta)
            .into_iter()
            .map(|caminho| (fs::read(&caminho).unwrap(), caminho))
            .collect();
        lista.sort();
        lista
    };
    let antes = fotografia(cena.pasta.path());
    let exame = exame(cena.pasta.path());
    assert!(exame.tudo_bem(), "{:?}", exame.problemas);
    assert_eq!((exame.itens, exame.originais), (2, 2));
    assert!(fotografia(cena.pasta.path()) == antes);
}

#[test]
fn conferir_funciona_com_a_biblioteca_aberta_e_consertar_espera() {
    let cena = cena();
    let _aberta = abrir(cena.pasta.path());
    assert!(exame(cena.pasta.path()).tudo_bem());
    let resposta = consertar(
        cena.pasta.path(),
        Autor::manutencao("teste"),
        Efeito::Gravar,
        &|_, _| {},
    );
    assert!(matches!(resposta, Err(Erro::BibliotecaEmUso)));
}

fn estragar(cena: &Cena, dano: &str) {
    let raiz = cena.pasta.path();
    match dano {
        "original sumiu" => {
            fs::remove_file(&cena.original_da_nota).expect("o teste prepara o que precisa")
        }
        "original mudou" => {
            liberar(&cena.original_da_nota);
            fs::write(&cena.original_da_nota, "um dois trÊs")
                .expect("o teste prepara o que precisa");
        }
        "arquivo sem registro" => {
            let nome = blake3::hash(b"perdido").to_hex().to_string();
            fs::create_dir_all(raiz.join("originais").join(&nome[..2]))
                .expect("o teste prepara o que precisa");
            let caminho = raiz.join("originais").join(&nome[..2]).join(nome + ".txt");
            fs::write(caminho, "perdido").expect("o teste prepara o que precisa");
        }
        "arquivo estranho" => {
            texto(&raiz.join("originais"), "largado aqui.txt", "estranho");
        }
        "copia pela metade" => {
            texto(&raiz.join("originais/.entrando"), "metade", "um do");
        }
        "miniatura sumiu" => {
            Connection::open(raiz.join("miniaturas.db"))
                .expect("o teste prepara o que precisa")
                .execute("DELETE FROM miniatura", [])
                .expect("o teste prepara o que precisa");
        }
        "miniatura sem dono" => {
            Connection::open(raiz.join("miniaturas.db"))
                .expect("o teste prepara o que precisa")
                .execute("INSERT INTO miniatura VALUES (zeroblob(32), x'00')", [])
                .expect("o teste prepara o que precisa");
        }
        "miniaturas ilegiveis" => {
            fs::write(raiz.join("miniaturas.db"), [9; 5000]).expect("o teste prepara o que precisa")
        }
        "busca atrasada" => {
            banco(raiz)
                .execute("UPDATE item SET nome = 'outro nome.txt'", [])
                .expect("o teste prepara o que precisa");
        }
        "indice quebrado" => {
            banco(raiz)
                .execute("INSERT INTO busca (busca) VALUES ('delete-all')", [])
                .expect("o teste prepara o que precisa");
        }
        outro => unreachable!("{outro}"),
    }
}

const DANOS: [&str; 10] = [
    "original sumiu",
    "original mudou",
    "arquivo sem registro",
    "arquivo estranho",
    "copia pela metade",
    "miniatura sumiu",
    "miniatura sem dono",
    "miniaturas ilegiveis",
    "busca atrasada",
    "indice quebrado",
];

#[test]
fn cada_dano_e_encontrado_e_consertar_duas_vezes_da_no_mesmo() {
    for dano in DANOS {
        let cena = cena();
        let raiz = cena.pasta.path();
        estragar(&cena, dano);
        let achado = exame(raiz);
        assert_eq!(achado.problemas.len(), 1, "{dano}: {:?}", achado.problemas);
        let plano = conserto(raiz, Efeito::Simular);
        assert_eq!(plano.exame, achado, "{dano}");
        assert_eq!(exame(raiz), achado, "{dano}: simular mudou algo");
        let feito = conserto(raiz, Efeito::Gravar);
        assert_eq!(feito.exame.problemas, achado.problemas, "{dano}");
        assert!(feito.copia.unwrap().is_file(), "{dano}");
        let depois = exame(raiz);
        let perda = dano.starts_with("original");
        assert_eq!(depois.tudo_bem(), !perda, "{dano}: {:?}", depois.problemas);
        assert!(
            !depois.problemas.iter().any(Problema::tem_conserto),
            "{dano}"
        );
        assert_eq!(conserto(raiz, Efeito::Gravar).copia, None, "{dano}");
        assert_eq!(exame(raiz), depois, "{dano}");
        assert!(
            Leitor::abrir(raiz).unwrap().ficha(cena.foto).is_ok(),
            "{dano}"
        );
    }
}

#[test]
fn todos_os_danos_juntos_sao_consertados_de_uma_vez() {
    let cena = cena();
    let raiz = cena.pasta.path();
    for dano in DANOS {
        if !matches!(
            dano,
            "original mudou" | "miniatura sumiu" | "miniatura sem dono"
        ) {
            estragar(&cena, dano);
        }
    }
    conserto(raiz, Efeito::Gravar);
    let leitor = Leitor::abrir(raiz).unwrap();
    let pastas = leitor.pastas().unwrap();
    assert_eq!(
        (pastas[0].nome.as_str(), pastas[0].itens),
        ("Recuperados", 2)
    );
    assert_eq!(leitor.ficha(cena.nota).unwrap().situacao, Situacao::Sumiu);
    let ceu = rookery_store::Consulta::default().com(Regra::Texto("ceu".into()));
    assert_eq!(leitor.contar(&ceu).unwrap(), 1);
    drop(leitor);
    assert_eq!(exame(raiz).problemas.len(), 1);
}

#[test]
fn original_que_volta_deixa_de_ficar_marcado() {
    let cena = cena();
    let raiz = cena.pasta.path();
    let guardado = fs::read(&cena.original_da_foto).unwrap();
    fs::remove_file(&cena.original_da_foto).unwrap();
    conserto(raiz, Efeito::Gravar);
    fs::write(&cena.original_da_foto, guardado).unwrap();
    assert!(matches!(
        exame(raiz).problemas[..],
        [Problema::OriginalVoltou { .. }]
    ));
    conserto(raiz, Efeito::Gravar);
    assert!(exame(raiz).tudo_bem());
    let ficha = Leitor::abrir(raiz).unwrap().ficha(cena.foto).unwrap();
    assert_eq!(ficha.situacao, Situacao::Inteiro);
}

#[test]
fn conserto_que_falha_no_meio_deixa_tudo_como_estava() {
    let cena = cena();
    let raiz = cena.pasta.path();
    estragar(&cena, "original sumiu");
    estragar(&cena, "arquivo sem registro");
    banco(raiz)
        .execute_batch(
            "CREATE TRIGGER falhar BEFORE INSERT ON item BEGIN
                 SELECT raise(ABORT, 'falha de propósito');
             END",
        )
        .unwrap();
    let antes = exame(raiz);
    let resposta = consertar(raiz, Autor::manutencao("teste"), Efeito::Gravar, &|_, _| {});
    assert!(matches!(resposta, Err(Erro::Banco(_))));
    assert_eq!(exame(raiz), antes);
}

#[test]
fn banco_danificado_volta_da_copia_do_dia_e_recupera_o_que_entrou_depois() {
    let cena = cena();
    let raiz = cena.pasta.path();
    let mut biblioteca = abrir(raiz);
    assert!(biblioteca.copiar_o_dia().unwrap().is_some());
    assert!(biblioteca.copiar_o_dia().unwrap().is_none());
    guardar_texto(&mut biblioteca, "depois.txt", "entrou depois da cópia");
    drop(biblioteca);
    fs::write(raiz.join("rookery.db"), [3; 60_000]).unwrap();
    assert_eq!(exame(raiz).problemas, [Problema::BancoDanificado]);
    let feito = conserto(raiz, Efeito::Gravar);
    assert!(feito.copia.unwrap().is_file());
    assert!(exame(raiz).tudo_bem());
    let leitor = Leitor::abrir(raiz).unwrap();
    assert_eq!(leitor.quantos().unwrap(), 3);
    assert_eq!(leitor.ficha(cena.foto).unwrap().etiquetas, ["céu"]);
}

#[test]
fn banco_danificado_sem_copia_nenhuma_ainda_salva_os_arquivos() {
    let cena = cena();
    let raiz = cena.pasta.path();
    fs::write(raiz.join("rookery.db"), [3; 60_000]).unwrap();
    conserto(raiz, Efeito::Gravar);
    assert!(exame(raiz).tudo_bem());
    let leitor = Leitor::abrir(raiz).unwrap();
    assert_eq!(leitor.quantos().unwrap(), 2);
    assert_eq!(leitor.pastas().unwrap()[0].nome, "Recuperados");
}

fn esvaziar(banco: &Path) {
    fs::write(banco, []).expect("o teste prepara o que precisa");
}

fn deixar_sem_tabelas(banco: &Path) {
    fs::remove_file(banco).expect("o teste prepara o que precisa");
    Connection::open(banco)
        .and_then(|conexao| conexao.pragma_update(None, "journal_mode", "WAL"))
        .expect("o teste prepara o que precisa");
}

#[test]
fn miniaturas_sem_tabela_contam_como_nenhuma_e_nao_como_dano() {
    for interromper in [esvaziar, deixar_sem_tabelas] {
        let recente = pasta();
        drop(abrir(recente.path()));
        interromper(&recente.path().join("miniaturas.db"));
        assert_eq!(exame(recente.path()).problemas, []);

        let cena = cena();
        let raiz = cena.pasta.path();
        interromper(&raiz.join("miniaturas.db"));
        let problemas = exame(raiz).problemas;
        assert!(
            matches!(problemas[..], [Problema::MiniaturaFaltando { .. }]),
            "{problemas:?}"
        );
        conserto(raiz, Efeito::Gravar);
        assert!(exame(raiz).tudo_bem());
        let leitor = Leitor::abrir(raiz).unwrap();
        let ordem = leitor.ficha(cena.foto).unwrap().ordem;
        assert!(leitor.miniatura(ordem).unwrap().is_some());
    }
}

#[test]
fn miniaturas_ilegiveis_continuam_sendo_dano() {
    let cena = cena();
    let raiz = cena.pasta.path();
    fs::write(raiz.join("miniaturas.db"), [3; 60_000]).unwrap();
    assert_eq!(exame(raiz).problemas, [Problema::MiniaturasDanificadas]);
}

#[test]
fn biblioteca_que_nao_terminou_de_nascer_nao_e_dano() {
    for interromper in [esvaziar, deixar_sem_tabelas] {
        let (aberta, consertada) = (pasta(), pasta());
        for dentro in [&aberta, &consertada] {
            let banco = dentro.path().join("rookery.db");
            esvaziar(&banco);
            interromper(&banco);
            assert_eq!(
                exame(dentro.path()).problemas,
                [Problema::FormatoAntigo { versao: 0 }]
            );
        }
        drop(abrir(aberta.path()));
        assert!(exame(aberta.path()).tudo_bem());
        assert_eq!(conserto(consertada.path(), Efeito::Gravar).copia, None);
        assert!(!consertada.path().join("copias").exists());
        assert!(exame(consertada.path()).tudo_bem());
    }
}

fn com_um_so_sinal_de_uso(sinal: &str) -> TempDir {
    let dentro = pasta();
    let raiz = dentro.path();
    let mut biblioteca = abrir(raiz);
    biblioteca
        .criar_pasta("Viagem", None)
        .expect("o teste prepara o que precisa");
    match sinal {
        "arquivo guardado" | "originais sem leitura" => {
            guardar_texto(&mut biblioteca, "a.txt", "um");
        }
        "copia do dia" => {
            biblioteca
                .copiar_o_dia()
                .expect("o teste prepara o que precisa");
        }
        "documento de um app" => {
            let do_app = biblioteca
                .pasta_do_app()
                .expect("o teste prepara o que precisa");
            texto(&do_app, "pagina.md", "texto");
        }
        _ => {}
    }
    drop(biblioteca);
    if !sinal.starts_with("miniaturas") {
        fs::remove_file(raiz.join("miniaturas.db")).expect("o teste prepara o que precisa");
    }
    match sinal {
        "miniaturas ilegiveis" => {
            fs::write(raiz.join("miniaturas.db"), [3; 60_000])
                .expect("o teste prepara o que precisa");
        }
        "originais sem leitura" => {
            fs::set_permissions(raiz.join("originais"), Permissions::from_mode(0o000))
                .expect("o teste prepara o que precisa");
        }
        "originais em um disco desligado" => {
            symlink("/disco/desligado", raiz.join("originais"))
                .expect("o teste prepara o que precisa");
        }
        _ => {}
    }
    match sinal {
        "banco sem a linha da versao" => banco(raiz).execute_batch("DELETE FROM versao"),
        "banco sem a tabela da versao" => banco(raiz).execute_batch("DROP TABLE versao"),
        _ => {
            esvaziar(&raiz.join("rookery.db"));
            Ok(())
        }
    }
    .expect("o teste prepara o que precisa");
    dentro
}

const SINAIS_DE_USO: [&str; 9] = [
    "arquivo guardado",
    "copia do dia",
    "documento de um app",
    "miniaturas com tabela",
    "miniaturas ilegiveis",
    "banco sem a linha da versao",
    "banco sem a tabela da versao",
    "originais sem leitura",
    "originais em um disco desligado",
];

fn devolver_a_leitura(originais: &Path) {
    if originais.is_dir() {
        fs::set_permissions(originais, Permissions::from_mode(0o755))
            .expect("o teste prepara o que precisa");
    }
}

#[test]
fn um_so_sinal_de_uso_basta_para_o_banco_perdido_ser_dano() {
    let mut calados = SINAIS_DE_USO.to_vec();
    calados.retain(|sinal| {
        let dentro = com_um_so_sinal_de_uso(sinal);
        let problemas = exame(dentro.path()).problemas;
        devolver_a_leitura(&dentro.path().join("originais"));
        problemas != [Problema::BancoDanificado]
    });
    assert!(calados.is_empty(), "o exame não acusou: {calados:?}");
}

#[test]
fn banco_perdido_tem_conserto_e_volta_o_que_ainda_existe() {
    for sinal in SINAIS_DE_USO {
        if ["originais em um disco desligado", "miniaturas ilegiveis"].contains(&sinal) {
            continue;
        }
        let dentro = com_um_so_sinal_de_uso(sinal);
        let raiz = dentro.path();
        devolver_a_leitura(&raiz.join("originais"));
        conserto(raiz, Efeito::Gravar);
        assert!(exame(raiz).tudo_bem(), "{sinal}");
        let pastas = Leitor::abrir(raiz).unwrap().pastas().unwrap();
        let nomes: Vec<_> = pastas.iter().map(|pasta| pasta.nome.as_str()).collect();
        let esperadas: &[&str] = match sinal {
            "copia do dia" => &["Viagem"],
            "arquivo guardado" | "originais sem leitura" => &["Recuperados"],
            _ => &[],
        };
        assert_eq!(nomes, esperadas, "{sinal}");
    }
}

#[test]
fn copia_inteira_abre_sozinha_e_traz_tudo_de_volta() {
    let cena = cena();
    let raiz = cena.pasta.path();
    let fora = pasta();
    let copia = fora.path().join("copia");
    let mut biblioteca = abrir(raiz);
    let do_app = biblioteca.pasta_do_app().unwrap().join("ajustes.json");
    fs::write(&do_app, "{}").unwrap();
    let copiado = biblioteca.copiar_tudo(&copia, &|_, _| {}).unwrap();
    assert_eq!((copiado.originais, copiado.faltando), (2, 0));
    assert!(exame(&copia).tudo_bem());
    biblioteca.renomear(cena.nota, "mudou.txt").unwrap();
    biblioteca.mandar_para_lixeira(&[cena.foto]).unwrap();
    biblioteca.esvaziar_lixeira(Duration::ZERO).unwrap();
    assert!(matches!(
        restaurar(raiz, &copia, Efeito::Gravar, &|_, _| {}),
        Err(Erro::BibliotecaEmUso)
    ));
    drop(biblioteca);
    fs::remove_file(&do_app).unwrap();
    restaurar(raiz, &copia, Efeito::Gravar, &|_, _| {}).unwrap();
    assert!(
        exame(raiz)
            .problemas
            .iter()
            .all(|problema| matches!(problema, Problema::MiniaturaFaltando { .. }))
    );
    abrir(raiz)
        .refazer_miniaturas(Quais::Faltando, &|_, _| {})
        .unwrap();
    assert!(exame(raiz).tudo_bem());
    let leitor = Leitor::abrir(raiz).unwrap();
    assert_eq!(leitor.ficha(cena.nota).unwrap().nome, "nota.txt");
    assert!(leitor.original(cena.foto).unwrap().is_file());
    assert!(do_app.is_file());
}

#[test]
fn copia_nao_vai_para_dentro_da_biblioteca_nem_por_cima_de_outra_coisa() {
    let cena = cena();
    let biblioteca = abrir(cena.pasta.path());
    assert!(matches!(
        biblioteca.copiar_tudo(&cena.pasta.path().join("copia"), &|_, _| {}),
        Err(Erro::CopiaDentroDaBiblioteca)
    ));
    let ocupada = pasta();
    texto(ocupada.path(), "tese.txt", "importante");
    assert!(matches!(
        biblioteca.copiar_tudo(ocupada.path(), &|_, _| {}),
        Err(Erro::PastaOcupada { .. })
    ));
    drop(biblioteca);
    assert!(matches!(
        restaurar(
            cena.pasta.path(),
            &ocupada.path().join("tese.txt"),
            Efeito::Gravar,
            &|_, _| {}
        ),
        Err(Erro::CopiaIlegivel { .. })
    ));
    assert!(exame(cena.pasta.path()).tudo_bem());
}

#[test]
fn lixeira_poupa_o_que_uma_pagina_usa() {
    let cena = cena();
    let mut biblioteca = abrir(cena.pasta.path());
    biblioteca.dizer_usos("Viagem.md", &[cena.foto]).unwrap();
    biblioteca.dizer_usos("Diário.md", &[cena.foto]).unwrap();
    assert_eq!(
        biblioteca.leitor().unwrap().usos(cena.foto).unwrap().len(),
        2
    );
    biblioteca
        .mandar_para_lixeira(&[cena.foto, cena.nota])
        .unwrap();
    let cedo = biblioteca.esvaziar_lixeira(PRAZO_DA_LIXEIRA).unwrap();
    assert_eq!((cedo.itens, cedo.originais), (0, 0));
    let limpeza = biblioteca.esvaziar_lixeira(Duration::ZERO).unwrap();
    assert_eq!(
        (limpeza.itens, limpeza.em_uso, limpeza.originais),
        (1, 1, 1)
    );
    assert!(cena.original_da_foto.is_file());
    assert!(!cena.original_da_nota.exists());
    biblioteca.dizer_usos("Viagem.md", &[]).unwrap();
    biblioteca.dizer_usos("Diário.md", &[]).unwrap();
    assert_eq!(
        biblioteca.esvaziar_lixeira(Duration::ZERO).unwrap().itens,
        1
    );
    drop(biblioteca);
    assert!(exame(cena.pasta.path()).tudo_bem());
}

#[test]
fn apagar_de_vez_nao_leva_o_original_que_outro_item_usa() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let um = guardar_texto(&mut biblioteca, "a.txt", "igual");
    let dois = guardar_texto(&mut biblioteca, "b.txt", "igual");
    biblioteca.mandar_para_lixeira(&[um]).unwrap();
    let limpeza = biblioteca.esvaziar_lixeira(Duration::ZERO).unwrap();
    assert_eq!((limpeza.itens, limpeza.originais), (1, 0));
    assert!(biblioteca.original(dois).unwrap().is_file());
}

#[test]
fn simular_a_limpeza_diz_o_mesmo_e_nao_apaga() {
    let cena = cena();
    let mut biblioteca = abrir(cena.pasta.path());
    biblioteca.mandar_para_lixeira(&[cena.nota]).unwrap();
    let mut simulada = abrir(cena.pasta.path()).com_efeito(Efeito::Simular);
    let plano = simulada.esvaziar_lixeira(Duration::ZERO).unwrap();
    assert!(cena.original_da_nota.is_file());
    assert_eq!(biblioteca.esvaziar_lixeira(Duration::ZERO).unwrap(), plano);
    assert!(!cena.original_da_nota.exists());
}

#[test]
fn refazer_traz_miniaturas_e_busca_a_partir_dos_arquivos() {
    let cena = cena();
    let raiz = cena.pasta.path();
    estragar(&cena, "miniatura sumiu");
    estragar(&cena, "indice quebrado");
    let mut biblioteca = abrir(raiz);
    let feitas = biblioteca
        .refazer_miniaturas(Quais::Faltando, &|_, _| {})
        .unwrap();
    assert_eq!(feitas, 1);
    assert_eq!(
        biblioteca
            .refazer_miniaturas(Quais::Faltando, &|_, _| {})
            .unwrap(),
        0
    );
    assert_eq!(biblioteca.refazer_busca().unwrap(), 2);
    drop(biblioteca);
    assert!(exame(raiz).tudo_bem());
}

#[test]
fn endereco_da_biblioteca_fica_guardado() {
    let (ajustes, dentro) = (pasta(), pasta());
    let biblioteca: Biblioteca = abrir(dentro.path());
    let ajustes = Ajustes::em(ajustes.path().join("novo"));
    assert_eq!(ajustes.biblioteca(), None);
    ajustes
        .lembrar(biblioteca.id(), biblioteca.pasta())
        .unwrap();
    let endereco = ajustes.biblioteca().unwrap();
    assert_eq!(endereco.biblioteca, biblioteca.id());
    assert_eq!(endereco.caminho, fs::canonicalize(dentro.path()).unwrap());
}

#[test]
fn refazer_todas_da_miniatura_ao_que_antes_nao_tinha_previa() {
    let cena = cena();
    let raiz = cena.pasta.path();
    banco(raiz)
        .execute(
            "UPDATE conteudo SET situacao = 1, largura = 0, altura = 0 WHERE extensao = 'png'",
            [],
        )
        .unwrap();
    let mut biblioteca = abrir(raiz);
    let visto = biblioteca.leitor().unwrap().ultima_mudanca().unwrap();
    let feitas = biblioteca
        .refazer_miniaturas(Quais::Todas, &|_, _| {})
        .unwrap();
    assert_eq!(feitas, 1);
    let leitor = biblioteca.leitor().unwrap();
    let ficha = leitor.ficha(cena.foto).unwrap();
    assert_eq!((ficha.situacao, ficha.largura), (Situacao::Inteiro, 800));
    let mudancas = leitor.mudancas_desde(visto).unwrap();
    assert_eq!(mudancas.len(), 1);
    assert_eq!(
        (mudancas[0].item, mudancas[0].acao),
        (Some(cena.foto), rookery_store::Acao::Trocou)
    );
}
