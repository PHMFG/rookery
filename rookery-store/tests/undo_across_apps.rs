mod common;

use std::time::Duration;

use common::{abrir_como, guardar_texto, pasta, texto};
use rookery_store::{
    Autor, Avaliacao, Biblioteca, Consulta, Efeito, Erro, ItemId, PRAZO_DA_LIXEIRA, Regra, Rigor,
    consertar, examinar,
};
use rusqlite::Connection;

const UM_DIA: i64 = 24 * 60 * 60 * 1000;

fn dois_apps(raiz: &std::path::Path) -> (Biblioteca, Biblioteca) {
    (
        abrir_como(raiz, Autor::tela("primeiro")),
        abrir_como(raiz, Autor::tela("segundo")),
    )
}

fn etiquetas(biblioteca: &Biblioteca, item: ItemId) -> Vec<String> {
    biblioteca
        .leitor()
        .expect("o teste prepara o que precisa")
        .ficha(item)
        .expect("o teste prepara o que precisa")
        .etiquetas
}

fn achar(biblioteca: &Biblioteca, texto: &str) -> Vec<ItemId> {
    biblioteca
        .leitor()
        .expect("o teste prepara o que precisa")
        .identificadores(&Consulta::default().com(Regra::Texto(texto.into())))
        .expect("o teste prepara o que precisa")
}

fn envelhecer(raiz: &std::path::Path, dias: i64) {
    let recuo = dias * UM_DIA;
    Connection::open(raiz.join("rookery.db"))
        .expect("o teste prepara o que precisa")
        .execute_batch(&format!(
            "UPDATE item SET lixeira_em = lixeira_em - {recuo};
             UPDATE pasta SET lixeira_em = lixeira_em - {recuo};
             UPDATE operacao SET em = em - {recuo};"
        ))
        .expect("o teste prepara o que precisa");
}

#[test]
fn desfazer_a_etiqueta_nova_nao_tira_a_que_outro_app_pos() {
    let dentro = pasta();
    let (mut primeiro, mut segundo) = dois_apps(dentro.path());
    let um = guardar_texto(&mut primeiro, "um.txt", "um");
    let dois = guardar_texto(&mut primeiro, "dois.txt", "dois");
    primeiro.etiquetar(&[um], &["viagem"]).unwrap();
    segundo.etiquetar(&[dois], &["viagem"]).unwrap();
    let resposta = primeiro.desfazer();
    assert_eq!(etiquetas(&segundo, dois), ["viagem"], "{resposta:?}");
}

#[test]
fn desfazer_a_pasta_nova_nao_tira_o_que_outro_app_guardou_nela() {
    let dentro = pasta();
    let (mut primeiro, mut segundo) = dois_apps(dentro.path());
    let item = guardar_texto(&mut segundo, "um.txt", "um");
    let viagem = primeiro.criar_pasta("Viagem", None).unwrap();
    segundo.por_na_pasta(&[item], viagem).unwrap();
    let resposta = primeiro.desfazer();
    let ficha = segundo.leitor().unwrap().ficha(item).unwrap();
    assert_eq!(ficha.pastas, [viagem], "{resposta:?}");
}

#[test]
fn desfazer_o_nome_da_etiqueta_deixa_a_busca_em_dia_para_os_itens_do_outro_app() {
    let dentro = pasta();
    let (mut primeiro, mut segundo) = dois_apps(dentro.path());
    let um = guardar_texto(&mut primeiro, "um.txt", "um");
    let dois = guardar_texto(&mut primeiro, "dois.txt", "dois");
    primeiro.etiquetar(&[um], &["praia"]).unwrap();
    primeiro.renomear_etiqueta("praia", "litoral").unwrap();
    segundo.etiquetar(&[dois], &["litoral"]).unwrap();
    if primeiro.desfazer().is_ok() {
        assert_eq!(etiquetas(&segundo, dois), ["praia"]);
        assert_eq!(achar(&segundo, "praia"), [dois, um]);
        assert!(achar(&segundo, "litoral").is_empty());
    }
}

#[test]
fn desfazer_a_mudanca_de_pasta_nao_faz_um_ciclo() {
    let dentro = pasta();
    let (mut primeiro, mut segundo) = dois_apps(dentro.path());
    let mae = primeiro.criar_pasta("Mãe", None).unwrap();
    let filha = primeiro.criar_pasta("Filha", Some(mae)).unwrap();
    primeiro.mover_pasta(filha, None).unwrap();
    segundo.mover_pasta(mae, Some(filha)).unwrap();
    let resposta = primeiro.desfazer();
    let pastas = segundo.leitor().unwrap().pastas().unwrap();
    assert!(
        pastas.iter().any(|pasta| pasta.mae.is_none()),
        "nenhuma pasta ficou na raiz: {resposta:?} {pastas:?}"
    );
}

#[test]
fn desfazer_nao_esconde_uma_pasta_viva_dentro_de_uma_apagada() {
    let dentro = pasta();
    let (mut primeiro, mut segundo) = dois_apps(dentro.path());
    let mae = primeiro.criar_pasta("Mãe", None).unwrap();
    let filha = primeiro.criar_pasta("Filha", Some(mae)).unwrap();
    primeiro.mover_pasta(filha, None).unwrap();
    segundo.apagar_pasta(mae).unwrap();
    let resposta = primeiro.desfazer();
    let pastas = segundo.leitor().unwrap().pastas().unwrap();
    let presentes: Vec<_> = pastas.iter().map(|pasta| pasta.id).collect();
    assert!(
        pastas
            .iter()
            .all(|pasta| pasta.mae.is_none_or(|mae| presentes.contains(&mae))),
        "{resposta:?} {pastas:?}"
    );
}

#[test]
fn a_lixeira_ainda_se_esvazia_depois_de_desfazer_uma_mudanca_de_pasta() {
    let dentro = pasta();
    let (mut primeiro, mut segundo) = dois_apps(dentro.path());
    let avo = primeiro.criar_pasta("Avó", None).unwrap();
    let mae = primeiro.criar_pasta("Mãe", Some(avo)).unwrap();
    let filha = primeiro.criar_pasta("Filha", Some(mae)).unwrap();
    primeiro.mover_pasta(filha, None).unwrap();
    segundo.apagar_pasta(avo).unwrap();
    let desfeito = primeiro.desfazer();
    let limpeza = segundo.esvaziar_lixeira(Duration::ZERO);
    assert!(limpeza.is_ok(), "{desfeito:?} {limpeza:?}");
}

#[test]
fn desfazer_o_guardar_avisa_quando_outro_app_ja_organizou_o_item() {
    let dentro = pasta();
    let (mut primeiro, mut segundo) = dois_apps(dentro.path());
    let item = guardar_texto(&mut primeiro, "um.txt", "um");
    segundo.anotar(item, "texto escrito no outro app").unwrap();
    segundo.avaliar(&[item], Avaliacao::MAIOR).unwrap();
    let resposta = primeiro.desfazer();
    assert!(
        matches!(resposta, Err(Erro::MudouDepois)),
        "{resposta:?}, lixeira {:?}",
        segundo.leitor().unwrap().ficha(item).unwrap().lixeira_em
    );
}

#[test]
fn refazer_o_guardar_nao_tira_da_lixeira_o_que_outro_app_pos_la() {
    let dentro = pasta();
    let (mut primeiro, mut segundo) = dois_apps(dentro.path());
    let item = guardar_texto(&mut primeiro, "um.txt", "um");
    primeiro.desfazer().unwrap();
    segundo.trazer_da_lixeira(&[item]).unwrap();
    segundo.mandar_para_lixeira(&[item]).unwrap();
    let resposta = primeiro.refazer();
    let ficha = segundo.leitor().unwrap().ficha(item).unwrap();
    assert!(ficha.lixeira_em.is_some(), "{resposta:?}");
}

#[test]
fn desfazer_o_guardar_nao_adia_o_prazo_de_quem_ja_estava_na_lixeira() {
    let dentro = pasta();
    let (mut primeiro, mut segundo) = dois_apps(dentro.path());
    let item = guardar_texto(&mut primeiro, "um.txt", "um");
    segundo.mandar_para_lixeira(&[item]).unwrap();
    let antes = segundo.leitor().unwrap().ficha(item).unwrap().lixeira_em;
    std::thread::sleep(Duration::from_millis(5));
    let resposta = primeiro.desfazer();
    let depois = segundo.leitor().unwrap().ficha(item).unwrap().lixeira_em;
    assert_eq!(antes, depois, "{resposta:?}");
}

#[test]
fn refazer_o_guardar_de_um_item_ja_apagado_de_vez_nao_diz_que_deu_certo() {
    let dentro = pasta();
    let (mut primeiro, _) = dois_apps(dentro.path());
    guardar_texto(&mut primeiro, "um.txt", "um");
    primeiro.desfazer().unwrap();
    primeiro.esvaziar_lixeira(Duration::ZERO).unwrap();
    let resposta = primeiro.refazer();
    assert!(resposta.is_err(), "{resposta:?}, e nenhum item voltou");
}

#[test]
fn desfazer_uma_etiqueta_nunca_etiqueta_um_item_que_nasceu_depois() {
    let dentro = pasta();
    let (mut primeiro, mut segundo) = dois_apps(dentro.path());
    let outro = guardar_texto(&mut primeiro, "outro.txt", "outro");
    let velho = guardar_texto(&mut primeiro, "velho.txt", "velho");
    primeiro.etiquetar(&[outro], &["particular"]).unwrap();
    primeiro.etiquetar(&[velho], &["segredo"]).unwrap();
    primeiro.mandar_para_lixeira(&[velho]).unwrap();
    envelhecer(dentro.path(), 31);
    segundo.renomear_etiqueta("segredo", "particular").unwrap();
    let limpeza = primeiro.esvaziar_lixeira(PRAZO_DA_LIXEIRA).unwrap();
    assert_eq!(limpeza.itens, 1);
    let novo = guardar_texto(&mut primeiro, "novo.txt", "novo");
    let resposta = segundo.desfazer();
    let presentes = etiquetas(&primeiro, novo);
    assert!(presentes.is_empty(), "{resposta:?} {presentes:?}");
}

#[test]
fn numero_de_ordem_de_um_item_apagado_nao_serve_a_outro() {
    let dentro = pasta();
    let (mut primeiro, _) = dois_apps(dentro.path());
    let velho = guardar_texto(&mut primeiro, "velho.txt", "velho");
    let leitor = primeiro.leitor().unwrap();
    let ordem = leitor.entrada(velho).unwrap().unwrap().ordem;
    primeiro.mandar_para_lixeira(&[velho]).unwrap();
    primeiro.esvaziar_lixeira(Duration::ZERO).unwrap();
    let novo = guardar_texto(&mut primeiro, "novo.txt", "novo");
    let resposta = leitor.identificador(ordem);
    assert!(
        resposta.is_err(),
        "a ordem antiga agora é {resposta:?}, o novo é {novo}"
    );
}

#[test]
fn desfazer_o_conserto_nao_deixa_o_recuperado_ser_apagado_sem_lixeira() {
    let dentro = pasta();
    drop(dois_apps(dentro.path()));
    let nome = blake3::hash(b"unico no mundo").to_hex().to_string();
    let subpasta = dentro.path().join("originais").join(&nome[..2]);
    std::fs::create_dir_all(&subpasta).unwrap();
    let perdido = texto(&subpasta, &format!("{nome}.txt"), "unico no mundo");
    consertar(
        dentro.path(),
        Autor::manutencao("primeiro"),
        Efeito::Gravar,
        &|_, _| {},
    )
    .unwrap();
    let (mut primeiro, mut segundo) = dois_apps(dentro.path());
    let recuperado = achar(&segundo, &nome[..8])[0];
    segundo.etiquetar(&[recuperado], &["importante"]).unwrap();
    let resposta = primeiro.desfazer();
    segundo.esvaziar_lixeira(PRAZO_DA_LIXEIRA).unwrap();
    assert!(
        perdido.is_file(),
        "{resposta:?}: o arquivo foi apagado de vez"
    );
    assert!(segundo.leitor().unwrap().ficha(recuperado).is_ok());
}

#[test]
fn edicao_desfeita_nao_perde_a_versao_nova_na_proxima_limpeza() {
    let (fora, dentro) = (pasta(), pasta());
    let (mut primeiro, _) = dois_apps(dentro.path());
    let item = guardar_texto(&mut primeiro, "a.txt", "primeira versão");
    let nova = texto(fora.path(), "a.txt", "horas de trabalho");
    let preparado = Biblioteca::preparar(dentro.path(), &nova).unwrap();
    primeiro.trocar_conteudo(item, &preparado).unwrap();
    let editado = primeiro.original(item).unwrap();
    std::fs::remove_file(nova).unwrap();
    primeiro.desfazer().unwrap();
    primeiro.esvaziar_lixeira(PRAZO_DA_LIXEIRA).unwrap();
    let resposta = primeiro.refazer();
    assert!(
        editado.is_file() && resposta.is_ok(),
        "a edição tinha segundos, e o arquivo existe: {}, refazer: {resposta:?}",
        editado.is_file()
    );
}

#[test]
fn esvaziar_a_lixeira_agora_ainda_deixa_desfazer_o_que_nao_tem_a_ver_com_ela() {
    let dentro = pasta();
    let (mut primeiro, _) = dois_apps(dentro.path());
    let lixo = guardar_texto(&mut primeiro, "lixo.txt", "lixo");
    let foto = guardar_texto(&mut primeiro, "foto.txt", "foto");
    primeiro.mandar_para_lixeira(&[lixo]).unwrap();
    primeiro.renomear(foto, "outro nome.txt").unwrap();
    primeiro.esvaziar_lixeira(Duration::ZERO).unwrap();
    let resposta = primeiro.desfazer();
    assert!(resposta.is_ok(), "{resposta:?}");
}

#[test]
fn a_biblioteca_passa_no_exame_depois_de_desfazer_uma_etiqueta_dividida() {
    let dentro = pasta();
    let (mut primeiro, mut segundo) = dois_apps(dentro.path());
    let um = guardar_texto(&mut primeiro, "um.txt", "um");
    let dois = guardar_texto(&mut primeiro, "dois.txt", "dois");
    primeiro.etiquetar(&[um], &["viagem"]).unwrap();
    segundo.etiquetar(&[dois], &["viagem"]).unwrap();
    let resposta = primeiro.desfazer();
    let exame = examinar(dentro.path(), Rigor::Completo, &|_, _| {}).unwrap();
    assert!(exame.tudo_bem(), "{resposta:?} {:?}", exame.problemas);
}

#[test]
fn refazer_traz_o_ultimo_desfeito_e_nao_o_que_ja_tinha_sido_abandonado() {
    let dentro = pasta();
    let (mut primeiro, _) = dois_apps(dentro.path());
    let item = guardar_texto(&mut primeiro, "a.txt", "um");
    let nome = |primeiro: &Biblioteca| primeiro.leitor().unwrap().ficha(item).unwrap().nome;
    primeiro.renomear(item, "abandonado.txt").unwrap();
    primeiro.desfazer().unwrap();
    primeiro.renomear(item, "escolhido.txt").unwrap();
    primeiro.desfazer().unwrap();
    assert_eq!(nome(&primeiro), "a.txt");
    primeiro.refazer().unwrap();
    assert_eq!(nome(&primeiro), "escolhido.txt");
}

#[test]
fn desfazer_nao_tira_a_etiqueta_que_o_outro_app_tirou_e_pos_de_novo() {
    let dentro = pasta();
    let (mut primeiro, mut segundo) = dois_apps(dentro.path());
    let item = guardar_texto(&mut primeiro, "um.txt", "um");
    let outro = guardar_texto(&mut primeiro, "dois.txt", "dois");
    primeiro.etiquetar(&[outro], &["viagem"]).unwrap();
    primeiro.etiquetar(&[item], &["viagem"]).unwrap();
    segundo.tirar_etiqueta(&[item], "viagem").unwrap();
    segundo.etiquetar(&[item], &["viagem"]).unwrap();
    let resposta = primeiro.desfazer();
    assert_eq!(etiquetas(&segundo, item), ["viagem"], "{resposta:?}");
}

#[test]
fn trocar_o_conteudo_simulado_avisa_que_o_arquivo_saiu() {
    let (fora, dentro) = (pasta(), pasta());
    let (mut primeiro, _) = dois_apps(dentro.path());
    let item = guardar_texto(&mut primeiro, "a.txt", "um");
    let origem = texto(fora.path(), "b.txt", "dois");
    let preparado = Biblioteca::preparar(dentro.path(), &origem).unwrap();
    for original in common::arquivos(&dentro.path().join("originais")) {
        if std::fs::read_to_string(&original).unwrap() == "dois" {
            std::fs::remove_file(original).unwrap();
        }
    }
    let mut simulada =
        abrir_como(dentro.path(), Autor::terminal("primeiro")).com_efeito(Efeito::Simular);
    let plano = simulada.trocar_conteudo(item, &preparado);
    let feito = primeiro.trocar_conteudo(item, &preparado);
    assert_eq!(plano.is_ok(), feito.is_ok(), "{plano:?} {feito:?}");
}

#[test]
fn renomear_uma_etiqueta_que_nao_existe_avisa() {
    let dentro = pasta();
    let (mut primeiro, _) = dois_apps(dentro.path());
    let resposta = primeiro.renomear_etiqueta("não existe", "nova");
    assert!(resposta.is_err(), "{resposta:?}");
}
