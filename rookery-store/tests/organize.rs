mod common;

use std::fs;
use std::time::Duration;

use common::{abrir, abrir_como, guardar_texto, imagem, pasta, texto};
use rookery_store::{Autor, Avaliacao, Biblioteca, Consulta, Erro, Gesto, ItemId, Porta, Regra};
use rusqlite::Connection;

fn etiquetas(biblioteca: &Biblioteca, item: ItemId) -> Vec<String> {
    biblioteca
        .leitor()
        .expect("o teste prepara o que precisa")
        .ficha(item)
        .expect("o teste prepara o que precisa")
        .etiquetas
}

#[test]
fn item_fica_em_varias_pastas_sem_ser_copiado() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "a.txt", "um");
    let viagem = biblioteca.criar_pasta("Viagem", None).unwrap();
    let praia = biblioteca.criar_pasta("Praia", Some(viagem)).unwrap();
    biblioteca.por_na_pasta(&[item], viagem).unwrap();
    biblioteca.por_na_pasta(&[item], praia).unwrap();
    let leitor = biblioteca.leitor().unwrap();
    assert_eq!(leitor.ficha(item).unwrap().pastas, [praia, viagem]);
    assert!(
        leitor
            .pastas()
            .unwrap()
            .iter()
            .all(|pasta| pasta.itens == 1)
    );
    assert_eq!(common::arquivos(&dentro.path().join("originais")).len(), 1);
}

#[test]
fn pasta_nao_entra_dentro_dela_mesma() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let avo = biblioteca.criar_pasta("Avó", None).unwrap();
    let mae = biblioteca.criar_pasta("Mãe", Some(avo)).unwrap();
    let filha = biblioteca.criar_pasta("Filha", Some(mae)).unwrap();
    for destino in [avo, mae, filha] {
        assert!(matches!(
            biblioteca.mover_pasta(avo, Some(destino)),
            Err(Erro::PastaDentroDela)
        ));
    }
    biblioteca.mover_pasta(filha, Some(avo)).unwrap();
}

#[test]
fn apagar_pasta_leva_as_de_dentro_e_nunca_os_itens() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "a.txt", "um");
    let mae = biblioteca.criar_pasta("Mãe", None).unwrap();
    let filha = biblioteca.criar_pasta("Filha", Some(mae)).unwrap();
    biblioteca.por_na_pasta(&[item], filha).unwrap();
    biblioteca.apagar_pasta(mae).unwrap();
    let leitor = biblioteca.leitor().unwrap();
    assert!(leitor.pastas().unwrap().is_empty());
    assert_eq!(leitor.quantos().unwrap(), 1);
    biblioteca.trazer_pasta(mae).unwrap();
    assert_eq!(leitor.pastas().unwrap().len(), 2);
    assert_eq!(leitor.ficha(item).unwrap().pastas, [filha]);
}

#[test]
fn pasta_e_achada_pelo_nome_com_a_regra_de_quem_grava() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let leitor = biblioteca.leitor().unwrap();
    let achar = |nome: &str, mae| leitor.achar_pasta(nome, mae).unwrap();

    let ferias = biblioteca
        .criar_pasta("Fe\u{301}rias  de   verão", None)
        .unwrap();
    for escrito in [
        "Férias de verão",
        "Fe\u{301}rias de vera\u{303}o",
        "  Férias   de verão ",
    ] {
        assert_eq!(achar(escrito, None), Some(ferias), "{escrito:?}");
    }
    assert_eq!(achar("Ferias de verao", None), None);
    assert_eq!(achar("  ", None), None);

    let avo = biblioteca.criar_pasta("Avô", None).unwrap();
    assert_eq!(achar("Avó", None), None);
    assert_eq!(achar("Férias de verão", Some(avo)), None);
    let de_dentro = biblioteca
        .criar_pasta("Férias de verão", Some(avo))
        .unwrap();
    assert_eq!(achar("Férias de verão", Some(avo)), Some(de_dentro));
    assert_eq!(achar("Férias de verão", None), Some(ferias));

    let repetida = biblioteca.criar_pasta("Avô", None).unwrap();
    assert_eq!(achar("Avô", None), Some(avo), "vale a mais antiga");
    biblioteca.apagar_pasta(avo).unwrap();
    assert_eq!(achar("Avô", None), Some(repetida));
    assert_eq!(achar("Férias de verão", Some(avo)), None);
}

#[test]
fn etiqueta_nao_se_repete_por_causa_de_maiuscula_ou_espaco() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let um = guardar_texto(&mut biblioteca, "a.txt", "um");
    let dois = guardar_texto(&mut biblioteca, "b.txt", "dois");
    biblioteca.etiquetar(&[um], &["Pôr do sol"]).unwrap();
    biblioteca.etiquetar(&[dois], &["  pôr  do SOL "]).unwrap();
    let todas = biblioteca.leitor().unwrap().etiquetas().unwrap();
    assert_eq!(todas.len(), 1);
    assert_eq!((todas[0].nome.as_str(), todas[0].itens), ("Pôr do sol", 2));
}

#[test]
fn renomear_para_uma_etiqueta_que_existe_junta_as_duas() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let um = guardar_texto(&mut biblioteca, "a.txt", "um");
    let dois = guardar_texto(&mut biblioteca, "b.txt", "dois");
    biblioteca.etiquetar(&[um, dois], &["gato"]).unwrap();
    biblioteca.etiquetar(&[dois], &["felino"]).unwrap();
    biblioteca.renomear_etiqueta("gato", "Felino").unwrap();
    assert_eq!(etiquetas(&biblioteca, um), ["felino"]);
    assert_eq!(etiquetas(&biblioteca, dois), ["felino"]);
    biblioteca.desfazer().unwrap();
    assert_eq!(etiquetas(&biblioteca, um), ["gato"]);
    assert_eq!(etiquetas(&biblioteca, dois), ["felino", "gato"]);
}

#[test]
fn nome_vazio_e_recusado() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "a.txt", "um");
    assert!(matches!(
        biblioteca.renomear(item, "  "),
        Err(Erro::NomeVazio)
    ));
    assert!(matches!(
        biblioteca.criar_pasta("", None),
        Err(Erro::NomeVazio)
    ));
    assert!(matches!(
        biblioteca.etiquetar(&[item], &["\u{301}"]),
        Err(Erro::NomeVazio)
    ));
    assert!(etiquetas(&biblioteca, item).is_empty());
}

#[test]
fn lote_inteiro_volta_com_um_desfazer() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let itens: Vec<_> = (0..50)
        .map(|numero| {
            guardar_texto(
                &mut biblioteca,
                &format!("{numero}.txt"),
                &numero.to_string(),
            )
        })
        .collect();
    biblioteca.etiquetar(&itens, &["rua", "noite"]).unwrap();
    assert_eq!(biblioteca.desfazer().unwrap(), Gesto::Etiquetar);
    assert!(biblioteca.leitor().unwrap().etiquetas().unwrap().is_empty());
    assert_eq!(biblioteca.refazer().unwrap(), Gesto::Etiquetar);
    assert!(
        itens
            .iter()
            .all(|item| etiquetas(&biblioteca, *item).len() == 2)
    );
}

fn nomes(biblioteca: &Biblioteca, itens: &[ItemId]) -> Vec<String> {
    let leitor = biblioteca.leitor().expect("o teste prepara o que precisa");
    itens
        .iter()
        .map(|item| leitor.ficha(*item).expect("o item existe").nome)
        .collect()
}

fn achados(biblioteca: &Biblioteca, texto: &str) -> usize {
    biblioteca
        .leitor()
        .and_then(|leitor| leitor.contar(&Consulta::default().com(Regra::Texto(texto.to_owned()))))
        .expect("o teste prepara o que precisa")
}

#[test]
fn cem_nomes_novos_voltam_com_um_desfazer() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let itens: Vec<_> = (0..100)
        .map(|numero| {
            let conteudo = numero.to_string();
            guardar_texto(&mut biblioteca, &format!("IMG_{numero}.txt"), &conteudo)
        })
        .collect();
    let antes = nomes(&biblioteca, &itens);
    let novos: Vec<_> = itens
        .iter()
        .zip(1..)
        .map(|(item, numero)| (*item, format!("Praia {numero:03}.txt")))
        .collect();
    biblioteca.renomear_varios(&novos).unwrap();
    let escritos: Vec<_> = novos.iter().map(|(_, nome)| nome.clone()).collect();
    assert_eq!(nomes(&biblioteca, &itens), escritos);
    assert_eq!(
        (achados(&biblioteca, "praia"), achados(&biblioteca, "img_")),
        (100, 0)
    );
    let ultima = &biblioteca.leitor().unwrap().historico(1).unwrap()[0];
    assert_eq!((ultima.gesto, ultima.itens), (Gesto::Renomear, 100));
    assert_eq!(biblioteca.desfazer().unwrap(), Gesto::Renomear);
    assert_eq!(nomes(&biblioteca, &itens), antes);
    assert_eq!(
        (achados(&biblioteca, "praia"), achados(&biblioteca, "img_")),
        (0, 100)
    );
    assert_eq!(biblioteca.refazer().unwrap(), Gesto::Renomear);
    assert_eq!(nomes(&biblioteca, &itens), escritos);
}

#[test]
fn um_nome_ruim_no_meio_nao_muda_nenhum() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "a.txt", "um");
    let apagado = guardar_texto(&mut biblioteca, "b.txt", "dois");
    biblioteca.mandar_para_lixeira(&[apagado]).unwrap();
    biblioteca.esvaziar_lixeira(Duration::ZERO).unwrap();
    let antes = biblioteca.leitor().unwrap().historico(1).unwrap();
    assert!(matches!(
        biblioteca.renomear_varios(&[(item, "novo.txt"), (item, " ")]),
        Err(Erro::NomeVazio)
    ));
    assert!(matches!(
        biblioteca.renomear_varios(&[(item, "novo.txt"), (apagado, "outro.txt")]),
        Err(Erro::ItemInexistente)
    ));
    assert_eq!(nomes(&biblioteca, &[item]), ["a.txt"]);
    assert_eq!(biblioteca.leitor().unwrap().historico(1).unwrap(), antes);
}

#[test]
fn dois_itens_podem_trocar_de_nome_entre_si() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let itens = [
        guardar_texto(&mut biblioteca, "a.txt", "um"),
        guardar_texto(&mut biblioteca, "b.txt", "dois"),
    ];
    let trocados = [(itens[0], "b.txt"), (itens[1], "a.txt")];
    biblioteca.renomear_varios(&trocados).unwrap();
    assert_eq!(nomes(&biblioteca, &itens), ["b.txt", "a.txt"]);
    biblioteca.desfazer().unwrap();
    assert_eq!(nomes(&biblioteca, &itens), ["a.txt", "b.txt"]);
}

#[test]
fn desfazer_e_refazer_passam_por_todos_os_gestos() {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "a.txt", "um");
    let outra = texto(fora.path(), "outra.txt", "dois");
    let outra = Biblioteca::preparar(dentro.path(), &outra).unwrap();
    let pasta = biblioteca.criar_pasta("Mãe", None).unwrap();
    biblioteca.renomear(item, "b.txt").unwrap();
    biblioteca.anotar(item, "lembrar disso").unwrap();
    biblioteca.avaliar(&[item], Avaliacao::MAIOR).unwrap();
    biblioteca.etiquetar(&[item], &["rua"]).unwrap();
    biblioteca.por_na_pasta(&[item], pasta).unwrap();
    biblioteca.trocar_conteudo(item, &outra).unwrap();
    biblioteca.renomear_pasta(pasta, "Tia").unwrap();
    biblioteca
        .salvar_consulta("Ruas", &Consulta::default())
        .unwrap();
    biblioteca.mandar_para_lixeira(&[item]).unwrap();
    let leitor = biblioteca.leitor().unwrap();
    let depois = leitor.ficha(item).unwrap();
    let mut gestos = 0;
    while biblioteca.desfazer().is_ok() {
        gestos += 1;
    }
    assert_eq!(gestos, 11);
    let antes = leitor.ficha(item).unwrap();
    assert_eq!((antes.nome.as_str(), antes.nota.as_str()), ("a.txt", ""));
    assert_eq!(
        (antes.versoes, antes.etiquetas.len(), antes.pastas.len()),
        (0, 0, 0)
    );
    assert!(antes.lixeira_em.is_some());
    assert!(leitor.pastas().unwrap().is_empty());
    assert!(leitor.consultas_salvas().unwrap().is_empty());
    while biblioteca.refazer().is_ok() {
        gestos -= 1;
    }
    assert_eq!(gestos, 0);
    assert_eq!(leitor.ficha(item).unwrap(), depois);
}

#[test]
fn mudanca_nova_apaga_o_que_dava_para_refazer() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "a.txt", "um");
    biblioteca.renomear(item, "b.txt").unwrap();
    biblioteca.desfazer().unwrap();
    biblioteca.renomear(item, "c.txt").unwrap();
    assert!(matches!(biblioteca.refazer(), Err(Erro::NadaParaDesfazer)));
}

#[test]
fn desfazer_nao_passa_por_cima_do_que_outro_app_mudou() {
    let dentro = pasta();
    let mut um = abrir_como(dentro.path(), Autor::tela("um"));
    let mut dois = abrir_como(dentro.path(), Autor::tela("dois"));
    let item = guardar_texto(&mut um, "a.txt", "um");
    um.anotar(item, "nota").unwrap();
    um.renomear(item, "de-um.txt").unwrap();
    dois.renomear(item, "de-dois.txt").unwrap();
    assert!(matches!(um.desfazer(), Err(Erro::MudouDepois)));
    let leitor = um.leitor().unwrap();
    assert_eq!(leitor.ficha(item).unwrap().nome, "de-dois.txt");
    assert_eq!(um.desfazer().unwrap(), Gesto::Anotar);
    assert_eq!(leitor.ficha(item).unwrap().nota, "");
}

#[test]
fn historico_completa_o_limite_quando_ha_gestos_de_uma_versao_mais_nova() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "a.txt", "um");
    for nome in ["b.txt", "c.txt", "d.txt"] {
        biblioteca.renomear(item, nome).unwrap();
    }
    Connection::open(dentro.path().join("rookery.db"))
        .unwrap()
        .execute("UPDATE operacao SET gesto = 200 WHERE numero > 2", [])
        .unwrap();
    let leitor = biblioteca.leitor().unwrap();
    let gestos = |limite| -> Vec<Gesto> {
        let historico = leitor.historico(limite).unwrap();
        historico.iter().map(|operacao| operacao.gesto).collect()
    };
    assert_eq!(gestos(1), [Gesto::Renomear]);
    assert_eq!(gestos(9), [Gesto::Renomear, Gesto::Guardar]);
}

#[test]
fn historico_diz_quem_mudou_e_por_onde() {
    let dentro = pasta();
    let mut tela = abrir_como(dentro.path(), Autor::tela("um"));
    let mut terminal = abrir_como(dentro.path(), Autor::terminal("um"));
    let item = guardar_texto(&mut tela, "a.txt", "um");
    terminal.etiquetar(&[item], &["rua"]).unwrap();
    let historico = tela.leitor().unwrap().historico(10).unwrap();
    let resumo: Vec<_> = historico
        .iter()
        .map(|operacao| (operacao.porta, operacao.gesto, operacao.itens))
        .collect();
    assert_eq!(
        resumo,
        [
            (Porta::Terminal, Gesto::Etiquetar, 1),
            (Porta::Tela, Gesto::Guardar, 1)
        ]
    );
}

#[test]
fn trocar_o_conteudo_guarda_a_versao_anterior() {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    let item = biblioteca
        .guardar(&imagem(fora.path(), "a.png", [1, 2, 3]))
        .unwrap()
        .item();
    let anterior = biblioteca.original(item).unwrap();
    let antes = fs::read(&anterior).unwrap();
    let editada = imagem(fora.path(), "b.png", [200, 2, 3]);
    let editada = Biblioteca::preparar(dentro.path(), &editada).unwrap();
    biblioteca.trocar_conteudo(item, &editada).unwrap();
    assert_ne!(biblioteca.original(item).unwrap(), anterior);
    assert_eq!(fs::read(&anterior).unwrap(), antes);
    assert_eq!(biblioteca.leitor().unwrap().ficha(item).unwrap().versoes, 1);
    biblioteca.desfazer().unwrap();
    assert_eq!(biblioteca.original(item).unwrap(), anterior);
}

#[test]
fn consulta_salva_continua_igual_depois_de_fechar() {
    let dentro = pasta();
    let consulta = Consulta::default()
        .com(Regra::Texto("gato".into()))
        .com(Regra::AvaliacaoMinima(Avaliacao::MAIOR))
        .com(Regra::Nao(Box::new(Regra::SemEtiqueta)));
    abrir(dentro.path())
        .salvar_consulta("Gatos bons", &consulta)
        .unwrap();
    let salvas = abrir(dentro.path())
        .leitor()
        .unwrap()
        .consultas_salvas()
        .unwrap();
    assert_eq!(salvas[0].consulta, consulta);
}
