use std::fs;
use std::time::Duration;

use rookery_macos::{Failure, draw, paint, pdf_text};

fn pdf(phrase: &str) -> Vec<u8> {
    let content = format!("BT /F1 24 Tf 40 100 Td ({phrase}) Tj ET");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 200] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let mut written = "%PDF-1.4\n".to_owned();
    let mut offsets = Vec::new();
    for (number, object) in objects.iter().enumerate() {
        offsets.push(written.len());
        written += &format!("{} 0 obj\n{object}\nendobj\n", number + 1);
    }
    let xref_offset = written.len();
    written += "xref\n0 6\n0000000000 65535 f \n";
    for offset in offsets {
        written += &format!("{offset:010} 00000 n \n");
    }
    written += &format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n");
    written.into_bytes()
}

#[test]
fn pdf_text_and_first_page_come_out() {
    let folder = tempfile::tempdir().unwrap();
    let source = folder.path().join("receita.pdf");
    fs::write(&source, pdf("Bolo de cenoura")).unwrap();
    assert_eq!(pdf_text(&source, 500).unwrap(), "Bolo de cenoura");
    assert_eq!(pdf_text(&source, 4).unwrap(), "Bolo");
    let destination = folder.path().join("previa.png");
    draw(&source, &destination, 256, Duration::from_secs(20)).unwrap();
    assert!(fs::read(destination).unwrap().starts_with(b"\x89PNG"));
}

#[test]
fn bitmap_brings_the_page_pixels_in_srgb() {
    let folder = tempfile::tempdir().unwrap();
    let source = folder.path().join("receita.pdf");
    fs::write(&source, pdf("Bolo de cenoura")).unwrap();
    let bitmap = paint(&source, 256, Duration::from_secs(20)).unwrap();
    assert_eq!((bitmap.width, bitmap.height), (256, 128));
    let (pixels, remainder) = bitmap.rgba.as_chunks::<4>();
    assert_eq!((pixels.len(), remainder.len()), (256 * 128, 0));
    assert_eq!(pixels[256 * 64 + 5], [255; 4]);
    assert!(pixels.iter().any(|[red, ..]| *red < 90));
}

#[test]
fn file_unknown_to_macos_becomes_a_failure() {
    let folder = tempfile::tempdir().unwrap();
    let source = folder.path().join("nada.xyz");
    fs::write(&source, "nada").unwrap();
    assert_eq!(pdf_text(&source, 500), None);
    let destination = folder.path().join("previa.png");
    let failure = draw(&source, &destination, 256, Duration::from_secs(20)).unwrap_err();
    assert!(matches!(failure, Failure::NoPreview(_)), "{failure}");
    assert!(!destination.exists());
    let failure = paint(&source, 256, Duration::from_secs(20)).unwrap_err();
    assert!(matches!(failure, Failure::NoPreview(_)), "{failure}");
}
