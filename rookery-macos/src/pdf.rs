use std::path::Path;

use objc2::AnyThread;
use objc2::rc::autoreleasepool;
use objc2_pdf_kit::PDFDocument;

use crate::preview::endereco;

#[expect(
    unsafe_code,
    reason = "o leitor de PDF do macOS só tem chamadas de Objective-C"
)]
pub fn texto_do_pdf(origem: &Path, letras: usize) -> Option<String> {
    autoreleasepool(|_| {
        let documento =
            unsafe { PDFDocument::initWithURL(PDFDocument::alloc(), &endereco(origem)) }?;
        let mut texto = String::new();
        for numero in 0..unsafe { documento.pageCount() } {
            if texto.len() >= letras {
                break;
            }
            let pagina = unsafe { documento.pageAtIndex(numero) };
            if let Some(escrito) = pagina.and_then(|pagina| unsafe { pagina.string() }) {
                texto.push_str(&escrito.to_string());
                texto.push('\n');
            }
        }
        let curto = texto.chars().take(letras).collect::<String>();
        Some(curto.trim().to_owned()).filter(|texto| !texto.is_empty())
    })
}
