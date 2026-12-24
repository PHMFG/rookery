use std::path::PathBuf;
use std::thread;

use rookery_report::{Identidade, instalar, ler, tentar};

#[test]
fn queda_vira_relato_sem_o_texto_do_usuario_e_trecho_protegido_nao() {
    let pasta = tempfile::tempdir().unwrap();
    let quedas: PathBuf = pasta.path().join("quedas");
    let identidade = Identidade {
        app: "galeria".into(),
        versao: "0.1.0".into(),
    };
    instalar(identidade, quedas.clone());
    assert_eq!(tentar(|| 7), Some(7));
    assert_eq!(tentar(|| -> u8 { unreachable!("imagem quebrada") }), None);
    assert!(ler(&quedas).is_empty());
    for segredo in 0..12 {
        let queda = thread::spawn(move || {
            assert!(segredo > 99, "abrindo carta-de-amor-{segredo}.pdf");
        });
        assert!(queda.join().is_err());
    }
    let relatos = ler(&quedas);
    assert_eq!(relatos.len(), 10);
    let relato = &relatos[0];
    assert_eq!(
        (relato.app.as_str(), relato.versao.as_str()),
        ("galeria", "0.1.0")
    );
    assert!(relato.arquivo.ends_with("tests/crashes.rs"));
    assert!(relato.linha > 0);
    assert!(
        relato
            .funcoes
            .iter()
            .any(|nome| nome.contains("queda_vira_relato"))
    );
    let escrito = format!("{relatos:?}");
    assert!(!escrito.contains("carta-de-amor") && !escrito.contains("/Users/"));
}
