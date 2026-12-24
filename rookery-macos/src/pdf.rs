use std::path::Path;

use objc2::AnyThread;
use objc2::rc::autoreleasepool;
use objc2_pdf_kit::PDFDocument;

use crate::preview::file_url;

#[expect(
    unsafe_code,
    reason = "o leitor de PDF do macOS só tem chamadas de Objective-C"
)]
pub fn pdf_text(source: &Path, max_chars: usize) -> Option<String> {
    autoreleasepool(|_| {
        let document =
            unsafe { PDFDocument::initWithURL(PDFDocument::alloc(), &file_url(source)) }?;
        let mut text = String::new();
        for number in 0..unsafe { document.pageCount() } {
            if text.len() >= max_chars {
                break;
            }
            let page = unsafe { document.pageAtIndex(number) };
            if let Some(page_text) = page.and_then(|page| unsafe { page.string() }) {
                text.push_str(&page_text.to_string());
                text.push('\n');
            }
        }
        let truncated = text.chars().take(max_chars).collect::<String>();
        Some(truncated.trim().to_owned()).filter(|text| !text.is_empty())
    })
}
