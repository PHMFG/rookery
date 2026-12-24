mod common;

use std::fs::{self, Permissions};
use std::io::{Seek, SeekFrom, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixDatagram;
use std::path::Path;
use std::time::Duration;

use common::{abrir, abrir_como, arquivos, guardar_texto, imagem, pasta, texto};
use rookery_store::{
    Autor, Consulta, Efeito, Leitor, Regra, Rigor, Tipo, consertar, examinar, restaurar,
};

fn permitir(caminho: &Path, modo: u32) {
    fs::set_permissions(caminho, Permissions::from_mode(modo))
        .expect("o teste prepara o que precisa");
}

#[test]
fn banco_estranho_de_um_app_nao_impede_a_copia_dos_arquivos() {
    let (dentro, fora) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    guardar_texto(&mut biblioteca, "a.txt", "um");
    texto(
        &biblioteca.pasta_do_app().unwrap(),
        "cache.db",
        "não é SQLite",
    );
    let resposta = biblioteca.copiar_tudo(&fora.path().join("copia"), &|_, _| {});
    assert!(resposta.is_ok(), "{resposta:?}");
}

#[test]
fn soquete_de_um_app_nao_impede_a_copia_dos_arquivos() {
    let (dentro, fora) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    guardar_texto(&mut biblioteca, "a.txt", "um");
    let soquete = biblioteca.pasta_do_app().unwrap().join("x.sock");
    let _aberto = UnixDatagram::bind(soquete).unwrap();
    let resposta = biblioteca.copiar_tudo(&fora.path().join("copia"), &|_, _| {});
    assert!(resposta.is_ok(), "{resposta:?}");
}

#[test]
fn copia_que_ja_foi_aberta_e_esta_em_um_disco_so_de_leitura_ainda_restaura() {
    let (dentro, fora) = (pasta(), pasta());
    let copia = fora.path().join("copia");
    let mut biblioteca = abrir(dentro.path());
    guardar_texto(&mut biblioteca, "a.txt", "um");
    biblioteca.copiar_tudo(&copia, &|_, _| {}).unwrap();
    drop(biblioteca);
    assert_eq!(abrir(&copia).leitor().unwrap().quantos().unwrap(), 1);
    permitir(&copia, 0o555);
    let resposta = restaurar(dentro.path(), &copia, Efeito::Gravar, &|_, _| {});
    permitir(&copia, 0o755);
    assert!(resposta.is_ok(), "{resposta:?}");
}

#[test]
fn copia_inteira_nao_leva_um_original_danificado_sem_avisar() {
    let (dentro, fora) = (pasta(), pasta());
    let copia = fora.path().join("copia");
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "a.txt", "conteúdo certo");
    let original = biblioteca.original(item).unwrap();
    permitir(&original, 0o644);
    fs::write(&original, "conteúdo ruim!").unwrap();
    let copiado = biblioteca.copiar_tudo(&copia, &|_, _| {}).unwrap();
    assert_ne!((copiado.originais, copiado.faltando), (1, 0));
}

#[test]
fn o_que_foi_apagado_de_vez_nao_volta_no_conserto_quando_a_limpeza_falha_no_meio() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let itens: Vec<_> = (0..6)
        .map(|numero| guardar_texto(&mut biblioteca, "a.txt", &format!("segredo {numero}")))
        .collect();
    let presa = biblioteca.original(itens[0]).unwrap();
    let presa = presa.parent().unwrap();
    permitir(presa, 0o555);
    biblioteca.mandar_para_lixeira(&itens).unwrap();
    let primeira = biblioteca.esvaziar_lixeira(Duration::ZERO);
    permitir(presa, 0o755);
    let segunda = biblioteca.esvaziar_lixeira(Duration::ZERO);
    let sobraram = arquivos(&dentro.path().join("originais")).len();
    drop(biblioteca);
    consertar(
        dentro.path(),
        Autor::manutencao("teste"),
        Efeito::Gravar,
        &|_, _| {},
    )
    .unwrap();
    let voltaram = Leitor::abrir(dentro.path()).unwrap().quantos().unwrap();
    assert_eq!(
        (sobraram, voltaram),
        (0, 0),
        "{primeira:?} e depois {segunda:?}"
    );
}

#[test]
fn miniaturas_estragadas_no_meio_nao_impedem_de_guardar() {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    for numero in 0..40 {
        let origem = imagem(fora.path(), &format!("{numero}.png"), [numero, 90, 200]);
        biblioteca.guardar(&origem).unwrap();
    }
    drop(biblioteca);
    let mut banco = fs::OpenOptions::new()
        .write(true)
        .open(dentro.path().join("miniaturas.db"))
        .unwrap();
    banco.seek(SeekFrom::Start(4096)).unwrap();
    banco.write_all(&[9; 60_000]).unwrap();
    drop(banco);
    let mut biblioteca = abrir(dentro.path());
    let resposta = biblioteca.guardar(&imagem(fora.path(), "nova.png", [250, 1, 1]));
    assert!(resposta.is_ok(), "{resposta:?}");
}

#[test]
fn o_tipo_segue_o_nome_do_item_e_nao_o_de_quem_guardou_primeiro() {
    let (fora, dentro) = (pasta(), pasta());
    let foto = imagem(fora.path(), "foto.png", [1, 2, 3]);
    let sem_nome = fora.path().join("download");
    fs::copy(&foto, &sem_nome).unwrap();
    let mut biblioteca = abrir(dentro.path());
    biblioteca.guardar(&sem_nome).unwrap();
    biblioteca.guardar(&foto).unwrap();
    let achadas = biblioteca
        .leitor()
        .unwrap()
        .contar(&Consulta::default().com(Regra::Tipo(Tipo::Imagem)))
        .unwrap();
    assert!(achadas >= 1, "foto.png não aparece em tipo:imagem");
}

#[test]
fn cada_app_tem_a_propria_pasta_mesmo_com_nomes_parecidos() {
    let dentro = pasta();
    let pastas: Vec<_> = ["Meu App", "Meu_App", "meu_app"]
        .iter()
        .map(|app| {
            let caminho = abrir_como(dentro.path(), Autor::tela(*app))
                .pasta_do_app()
                .unwrap();
            fs::write(caminho.join("quem.txt"), app).unwrap();
            caminho
        })
        .collect();
    for (caminho, app) in pastas.iter().zip(["Meu App", "Meu_App", "meu_app"]) {
        assert_eq!(fs::read_to_string(caminho.join("quem.txt")).unwrap(), app);
    }
}

#[test]
fn trocar_o_conteudo_de_volta_no_mesmo_milesimo_da_certo() {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "a.txt", "zero");
    let versoes = ["um", "dois"].map(|nome| {
        let origem = texto(fora.path(), nome, nome);
        rookery_store::Biblioteca::preparar(dentro.path(), &origem).unwrap()
    });
    let falhas: Vec<String> = (0..600)
        .filter_map(|numero| biblioteca.trocar_conteudo(item, &versoes[numero % 2]).err())
        .map(|erro| erro.to_string())
        .collect();
    assert!(falhas.is_empty(), "{} de 600: {}", falhas.len(), falhas[0]);
}

#[test]
fn exame_rapido_e_completo_concordam_em_uma_biblioteca_sadia_com_nomes_estranhos() {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    for nome in ["a.txt", ".oculto", "sem", "É.PNG", "x.tar.gz", "vazio.txt"] {
        let conteudo = if nome.starts_with("vazio") { "" } else { nome };
        biblioteca
            .guardar(&texto(fora.path(), nome, conteudo))
            .unwrap();
    }
    drop(biblioteca);
    for rigor in [Rigor::Rapido, Rigor::Completo] {
        let exame = examinar(dentro.path(), rigor, &|_, _| {}).unwrap();
        assert!(exame.tudo_bem(), "{:?}", exame.problemas);
    }
}

#[test]
fn vigia_pode_esperar_sem_prazo() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let mut vigia = biblioteca.leitor().unwrap().vigia().unwrap();
    guardar_texto(&mut biblioteca, "a.txt", "um");
    assert!(vigia.esperar(Duration::MAX).unwrap());
}
