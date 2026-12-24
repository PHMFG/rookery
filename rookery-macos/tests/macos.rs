use std::fs;
use std::time::Duration;

use rookery_macos::{Falha, desenhar, pintar, texto_do_pdf};

fn pdf(frase: &str) -> Vec<u8> {
    let desenho = format!("BT /F1 24 Tf 40 100 Td ({frase}) Tj ET");
    let objetos = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 200] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{desenho}\nendstream",
            desenho.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let mut escrito = "%PDF-1.4\n".to_owned();
    let mut lugares = Vec::new();
    for (numero, objeto) in objetos.iter().enumerate() {
        lugares.push(escrito.len());
        escrito += &format!("{} 0 obj\n{objeto}\nendobj\n", numero + 1);
    }
    let tabela = escrito.len();
    escrito += "xref\n0 6\n0000000000 65535 f \n";
    for lugar in lugares {
        escrito += &format!("{lugar:010} 00000 n \n");
    }
    escrito += &format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{tabela}\n%%EOF\n");
    escrito.into_bytes()
}

#[test]
fn o_texto_e_a_primeira_pagina_do_pdf_saem() {
    let pasta = tempfile::tempdir().unwrap();
    let origem = pasta.path().join("receita.pdf");
    fs::write(&origem, pdf("Bolo de cenoura")).unwrap();
    assert_eq!(texto_do_pdf(&origem, 500).unwrap(), "Bolo de cenoura");
    assert_eq!(texto_do_pdf(&origem, 4).unwrap(), "Bolo");
    let destino = pasta.path().join("previa.png");
    desenhar(&origem, &destino, 256, Duration::from_secs(20)).unwrap();
    assert!(fs::read(destino).unwrap().starts_with(b"\x89PNG"));
}

#[test]
fn a_pintura_traz_os_pontos_da_pagina_em_srgb() {
    let pasta = tempfile::tempdir().unwrap();
    let origem = pasta.path().join("receita.pdf");
    fs::write(&origem, pdf("Bolo de cenoura")).unwrap();
    let pintura = pintar(&origem, 256, Duration::from_secs(20)).unwrap();
    assert_eq!((pintura.largura, pintura.altura), (256, 128));
    let (pontos, sobra) = pintura.rgba.as_chunks::<4>();
    assert_eq!((pontos.len(), sobra.len()), (256 * 128, 0));
    assert_eq!(pontos[256 * 64 + 5], [255; 4]);
    assert!(pontos.iter().any(|[vermelho, ..]| *vermelho < 90));
}

#[test]
fn arquivo_que_o_macos_nao_conhece_vira_falha() {
    let pasta = tempfile::tempdir().unwrap();
    let origem = pasta.path().join("nada.xyz");
    fs::write(&origem, "nada").unwrap();
    assert_eq!(texto_do_pdf(&origem, 500), None);
    let destino = pasta.path().join("previa.png");
    let falha = desenhar(&origem, &destino, 256, Duration::from_secs(20)).unwrap_err();
    assert!(matches!(falha, Falha::SemPrevia(_)), "{falha}");
    assert!(!destino.exists());
    let falha = pintar(&origem, 256, Duration::from_secs(20)).unwrap_err();
    assert!(matches!(falha, Falha::SemPrevia(_)), "{falha}");
}
