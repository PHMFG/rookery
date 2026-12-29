use std::fmt::Write;
use std::time::{Duration, Instant};

use rookery_macos::paint;

#[test]
fn probe() {
    let folder = tempfile::tempdir().unwrap();
    let square = br#"<svg xmlns="http://www.w3.org/2000/svg" width="30" height="30"><rect width="30" height="30" fill="red"/></svg>"#;
    let wide = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 100"><rect width="400" height="100" fill="red"/></svg>"#;
    let page = b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 300]/Contents 4 0 R>>endobj\n4 0 obj<</Length 28>>stream\n1 0 0 rg 20 20 260 260 re f\nendstream endobj\ntrailer<</Root 1 0 R/Size 5>>\n%%EOF";
    let text = br"{\rtf1\ansi\f0\fs24 Beet salad\par}";
    let mut report = String::new();
    let mut refused = 0;
    for (name, data) in [
        ("square.svg", &square[..]),
        ("wide.svg", &wide[..]),
        ("page.pdf", &page[..]),
        ("text.rtf", &text[..]),
    ] {
        let path = folder.path().join(name);
        std::fs::write(&path, data).unwrap();
        for side in [
            256,
            1024,
            2048,
            3000,
            4096,
            8192,
            16384,
            u32::MAX,
            2048,
            256,
        ] {
            let start = Instant::now();
            let reply = paint(&path, side, Duration::from_secs(20))
                .map(|b| (b.width, b.height))
                .map_err(|e| e.to_string());
            refused += u32::from(side <= 2048 && reply.is_err());
            writeln!(
                report,
                "PROBE {name} {side}: {reply:?} {} ms",
                start.elapsed().as_millis()
            )
            .unwrap();
        }
    }
    assert_eq!(refused, 0, "\n{report}");
}
