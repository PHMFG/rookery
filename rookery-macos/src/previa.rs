use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::autoreleasepool;
use objc2::{AnyThread, Message};
use objc2_core_foundation::CGSize;
use objc2_foundation::{NSError, NSString, NSURL};
use objc2_quick_look_thumbnailing::{
    QLThumbnailGenerationRequest, QLThumbnailGenerationRequestRepresentationTypes,
    QLThumbnailGenerator,
};

use objc2_uniform_type_identifiers::UTType;

use crate::Falha;

const TIPO_PNG: &str = "public.png";

#[expect(
    unsafe_code,
    reason = "o gerador de prévias do macOS só tem chamadas de Objective-C"
)]
pub fn desenhar(origem: &Path, destino: &Path, lado: u32, prazo: Duration) -> Result<(), Falha> {
    autoreleasepool(|_| {
        let (avisar, chegada) = mpsc::channel();
        let ao_terminar = RcBlock::new(move |erro: *mut NSError| {
            let causa =
                unsafe { erro.as_ref() }.map(|erro| erro.localizedDescription().to_string());
            let _ninguem_espera_mais = avisar.send(causa);
        });
        let lado = f64::from(lado);
        let pedido = unsafe {
            QLThumbnailGenerationRequest::initWithFileAtURL_size_scale_representationTypes(
                QLThumbnailGenerationRequest::alloc(),
                &endereco(origem),
                CGSize {
                    width: lado,
                    height: lado,
                },
                1.0,
                QLThumbnailGenerationRequestRepresentationTypes::Thumbnail,
            )
        };
        let tipo = UTType::typeWithIdentifier(&NSString::from_str(TIPO_PNG))
            .ok_or_else(|| Falha::SemPrevia("o sistema não conhece PNG".to_owned()))?;
        let gerador = unsafe { QLThumbnailGenerator::sharedGenerator() }.retain();
        unsafe {
            gerador.saveBestRepresentationForRequest_toFileAtURL_asContentType_completionHandler(
                &pedido,
                &endereco(destino),
                &tipo,
                &ao_terminar,
            );
        }
        match chegada.recv_timeout(prazo) {
            Ok(None) => Ok(()),
            Ok(Some(causa)) => Err(Falha::SemPrevia(causa)),
            Err(_) => {
                unsafe { gerador.cancelRequest(&pedido) };
                Err(Falha::Demorou)
            }
        }
    })
}

pub(crate) fn endereco(caminho: &Path) -> objc2::rc::Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&caminho.to_string_lossy()))
}
