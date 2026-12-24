mod common;

use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::Command;

use common::{abrir, arquivos, guardar_texto, pasta, texto};
use rookery_store::{
    Autor, Biblioteca, Conserto, Efeito, Erro, Leitor, Problema, Rigor, Situacao, consertar,
    examinar,
};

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

fn rodar(programa: &str, argumentos: &[&str], alvo: &Path) {
    let saida = Command::new(programa)
        .args(argumentos)
        .arg(alvo)
        .output()
        .expect("o teste prepara o que precisa");
    assert!(saida.status.success(), "{saida:?}");
}

#[test]
fn guardar_de_novo_o_arquivo_bom_nao_aceita_o_danificado_no_lugar() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = texto(fora.path(), "tese.txt", "conteúdo certo");
    let mut biblioteca = abrir(dentro.path());
    let primeiro = biblioteca.guardar(&origem).unwrap().item();
    estragar(&biblioteca.original(primeiro).unwrap(), "lixo");
    let resposta = biblioteca.guardar(&origem);
    let guardado = biblioteca
        .original(resposta.as_ref().unwrap().item())
        .unwrap();
    assert_eq!(
        fs::read_to_string(guardado).unwrap(),
        "conteúdo certo",
        "{resposta:?}"
    );
}

#[test]
fn original_perdido_volta_ao_guardar_o_mesmo_conteudo_com_outra_extensao() {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    let primeiro = biblioteca
        .guardar(&texto(fora.path(), "a.jpg", "a mesma foto"))
        .unwrap()
        .item();
    fs::remove_file(biblioteca.original(primeiro).unwrap()).unwrap();
    let resposta = biblioteca.guardar(&texto(fora.path(), "a.jpeg", "a mesma foto"));
    assert!(resposta.is_ok(), "{resposta:?}");
}

#[test]
fn conserto_usa_o_mesmo_conteudo_com_outra_extensao_para_repor_o_perdido() {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    let item = biblioteca
        .guardar(&texto(fora.path(), "a.jpg", "a mesma foto"))
        .unwrap()
        .item();
    fs::remove_file(biblioteca.original(item).unwrap()).unwrap();
    let _ = biblioteca.guardar(&texto(fora.path(), "a.jpeg", "a mesma foto"));
    drop(biblioteca);
    let resposta = conserto(dentro.path());
    assert!(resposta.is_ok(), "{resposta:?}");
    assert!(
        Leitor::abrir(dentro.path())
            .unwrap()
            .original(item)
            .unwrap()
            .is_file()
    );
}

#[test]
fn item_reposto_ao_guardar_de_novo_deixa_de_constar_como_perdido() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = texto(fora.path(), "a.txt", "volta");
    let mut biblioteca = abrir(dentro.path());
    let item = biblioteca.guardar(&origem).unwrap().item();
    fs::remove_file(biblioteca.original(item).unwrap()).unwrap();
    drop(biblioteca);
    conserto(dentro.path()).unwrap();
    let mut biblioteca = abrir(dentro.path());
    let novo = biblioteca.guardar(&origem).unwrap().item();
    let ficha = biblioteca.leitor().unwrap().ficha(novo).unwrap();
    assert!(ficha.original.is_file());
    assert_ne!(ficha.situacao, Situacao::Sumiu);
}

#[test]
fn original_com_o_nome_em_maiuscula_nao_e_apagado_pelo_conserto() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "a.png", "único no mundo");
    let original = biblioteca.original(item).unwrap();
    drop(biblioteca);
    let trocado = original.with_extension("PNG");
    fs::rename(&original, &trocado).unwrap();
    if !original.is_file() {
        return;
    }
    let antes = problemas(dentro.path());
    let resposta = conserto(dentro.path());
    assert!(
        original.is_file(),
        "antes: {antes:?}\nconserto: {resposta:?}\nsobrou: {:?}",
        arquivos(&dentro.path().join("originais"))
    );
}

#[test]
fn atalho_para_fora_da_biblioteca_nao_faz_o_conserto_apagar_arquivos_de_fora() {
    let (fora, dentro) = (pasta(), pasta());
    let meu = texto(fora.path(), "tese.txt", "não é da biblioteca");
    guardar_texto(&mut abrir(dentro.path()), "a.txt", "um");
    symlink(fora.path(), dentro.path().join("originais/atalho")).unwrap();
    let resposta = conserto(dentro.path());
    assert!(meu.is_file(), "{resposta:?}");
}

#[test]
fn atalho_para_a_propria_pasta_nao_faz_o_conserto_apagar_os_originais() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "a.txt", "único no mundo");
    let original = biblioteca.original(item).unwrap();
    drop(biblioteca);
    let subpasta = original.parent().unwrap();
    symlink(subpasta, dentro.path().join("originais/atalho")).unwrap();
    let resposta = conserto(dentro.path());
    assert!(original.is_file(), "{resposta:?}");
}

#[test]
fn um_atalho_quebrado_nao_impede_o_resto_do_conserto() {
    let dentro = pasta();
    guardar_texto(&mut abrir(dentro.path()), "a.txt", "um");
    symlink("/nao/existe", dentro.path().join("originais/quebrado")).unwrap();
    texto(&dentro.path().join("originais"), "largado.txt", "salve-me");
    let resposta = conserto(dentro.path());
    assert!(resposta.is_ok(), "{resposta:?}");
}

#[test]
fn um_arquivo_sem_permissao_nao_impede_o_resto_do_conserto() {
    let dentro = pasta();
    guardar_texto(&mut abrir(dentro.path()), "a.txt", "um");
    let fechado = texto(&dentro.path().join("originais"), "fechado.txt", "fechado");
    fs::set_permissions(&fechado, Permissions::from_mode(0o000)).unwrap();
    texto(&dentro.path().join("originais"), "largado.txt", "salve-me");
    let resposta = conserto(dentro.path());
    assert!(resposta.is_ok(), "{resposta:?}");
}

#[test]
fn consertar_duas_vezes_termina_quando_o_original_mudou_e_ha_uma_copia_boa_largada() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "a.txt", "conteúdo certo");
    let original = biblioteca.original(item).unwrap();
    drop(biblioteca);
    estragar(&original, "conteúdo ruim!");
    texto(
        &dentro.path().join("originais"),
        "largado.txt",
        "conteúdo certo",
    );
    conserto(dentro.path()).unwrap();
    let restam = problemas(dentro.path());
    assert!(
        !restam.iter().any(Problema::tem_conserto),
        "o conserto não acaba nunca: {restam:?}"
    );
    assert_eq!(fs::read_to_string(original).unwrap(), "conteúdo certo");
}

#[test]
fn arquivo_protegido_no_finder_entra_na_biblioteca() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = texto(fora.path(), "protegido.txt", "contrato");
    rodar("/usr/bin/chflags", &["uchg"], &origem);
    let mut biblioteca = abrir(dentro.path());
    let resposta = biblioteca.guardar(&origem);
    rodar("/usr/bin/chflags", &["nouchg"], &origem);
    let presos = arquivos(&dentro.path().join("originais"));
    for preso in &presos {
        rodar("/usr/bin/chflags", &["nouchg"], preso);
    }
    assert!(resposta.is_ok(), "{resposta:?}, sobrou {presos:?}");
}

#[test]
fn tentar_guardar_um_arquivo_protegido_nao_trava_o_conserto() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = texto(fora.path(), "protegido.txt", "contrato");
    rodar("/usr/bin/chflags", &["uchg"], &origem);
    let guardado = abrir(dentro.path()).guardar(&origem).map(drop);
    rodar("/usr/bin/chflags", &["nouchg"], &origem);
    let resposta = conserto(dentro.path());
    for preso in arquivos(&dentro.path().join("originais")) {
        rodar("/usr/bin/chflags", &["nouchg"], &preso);
    }
    assert!(
        resposta.is_ok(),
        "guardar: {guardado:?}\nconserto: {resposta:?}"
    );
}

#[test]
fn arquivo_protegido_guardado_ainda_sai_da_biblioteca() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = texto(fora.path(), "protegido.txt", "contrato");
    rodar("/bin/chmod", &["+a", "everyone deny delete,write"], &origem);
    let mut biblioteca = abrir(dentro.path());
    let guardado = biblioteca.guardar(&origem);
    rodar("/bin/chmod", &["-N"], &origem);
    let resposta = guardado.and_then(|guardado| {
        biblioteca.mandar_para_lixeira(&[guardado.item()])?;
        biblioteca.esvaziar_lixeira(std::time::Duration::ZERO)
    });
    let presos = arquivos(&dentro.path().join("originais"));
    for preso in &presos {
        rodar("/bin/chmod", &["-N"], preso);
    }
    assert!(resposta.is_ok(), "{resposta:?}, sobrou {presos:?}");
}

#[test]
fn origem_estranha_e_recusada_sem_deixar_rastro() {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    let fechado = texto(fora.path(), "fechado.txt", "fechado");
    fs::set_permissions(&fechado, Permissions::from_mode(0o000)).unwrap();
    let quebrado = fora.path().join("quebrado");
    symlink("/nao/existe", &quebrado).unwrap();
    for origem in [
        fechado.as_path(),
        &quebrado,
        fora.path(),
        Path::new("/dev/null"),
        Path::new(""),
    ] {
        assert!(biblioteca.guardar(origem).is_err(), "{origem:?}");
    }
    assert!(arquivos(&dentro.path().join("originais")).is_empty());
    assert_eq!(biblioteca.leitor().unwrap().quantos().unwrap(), 0);
}

#[test]
fn nomes_estranhos_entram_e_sao_achados() {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    let longo = "ã".repeat(120) + ".txt";
    for (numero, nome) in [
        "Ação: nº 1.txt",
        ".escondido",
        "sem extensão",
        "ponto.",
        "a.b.c.d",
        "linha\nnova.txt",
        "aspas \" e '.txt",
        "100%_certo.txt",
        "🐱🐶.txt",
        "  espaços  .txt",
        longo.as_str(),
    ]
    .into_iter()
    .enumerate()
    {
        let origem = texto(fora.path(), nome, &numero.to_string());
        let item = biblioteca.guardar(&origem).unwrap().item();
        let ficha = biblioteca.leitor().unwrap().ficha(item).unwrap();
        assert_eq!(ficha.nome, nome);
        assert_eq!(
            fs::read_to_string(&ficha.original).unwrap(),
            numero.to_string()
        );
    }
    let atalho = fora.path().join("atalho.txt");
    symlink(fora.path().join("a.b.c.d"), &atalho).unwrap();
    let item = biblioteca.guardar(&atalho).unwrap().item();
    let original = biblioteca.original(item).unwrap();
    assert!(fs::symlink_metadata(original).unwrap().is_file());
    drop(biblioteca);
    assert_eq!(problemas(dentro.path()), []);
}

#[test]
fn arquivo_que_cresce_durante_a_copia_entra_inteiro_ou_nao_entra() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = fora.path().join("crescendo.log");
    fs::write(&origem, [1; 1_000_000]).unwrap();
    let mut biblioteca: Biblioteca = abrir(dentro.path());
    let parar = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|linhas| {
        let (origem, parar) = (&origem, &parar);
        linhas.spawn(move || {
            use std::io::Write;
            let mut arquivo = fs::OpenOptions::new().append(true).open(origem).unwrap();
            for _ in 0..5_000 {
                if parar.load(std::sync::atomic::Ordering::Relaxed) {
                    return;
                }
                arquivo.write_all(&[2; 1024]).unwrap();
            }
        });
        for _ in 0..15 {
            let item = biblioteca.guardar(origem).unwrap().item();
            let ficha = biblioteca.leitor().unwrap().ficha(item).unwrap();
            assert_eq!(fs::metadata(&ficha.original).unwrap().len(), ficha.bytes);
        }
        parar.store(true, std::sync::atomic::Ordering::Relaxed);
    });
    drop(biblioteca);
    assert_eq!(problemas(dentro.path()), []);
}
