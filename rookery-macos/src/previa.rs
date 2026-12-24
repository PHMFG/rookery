use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::{Retained, autoreleasepool};
use objc2::{AnyThread, Message};
use objc2_core_foundation::CGSize;
use objc2_foundation::{NSError, NSString, NSURL};
use objc2_quick_look_thumbnailing::{
    QLThumbnailGenerationRequest, QLThumbnailGenerationRequestRepresentationTypes,
    QLThumbnailGenerator, QLThumbnailRepresentation,
};

use objc2_uniform_type_identifiers::UTType;

use crate::{Falha, Pintura};

const TIPO_PNG: &str = "public.png";

#[expect(
    unsafe_code,
    reason = "o gerador de prévias do macOS só tem chamadas de Objective-C"
)]
pub fn desenhar(origem: &Path, destino: &Path, lado: u32, prazo: Duration) -> Result<(), Falha> {
    autoreleasepool(|_| {
        let tipo = UTType::typeWithIdentifier(&NSString::from_str(TIPO_PNG))
            .ok_or_else(|| Falha::SemPrevia("o sistema não conhece PNG".to_owned()))?;
        esperar(&pedido(origem, lado), prazo, |gerador, pedido, avisar| {
            let ao_terminar = RcBlock::new(move |erro: *mut NSError| {
                let resposta = causa(erro).map_or(Ok(()), |causa| Err(Falha::SemPrevia(causa)));
                let _ninguem_espera_mais = avisar.send(resposta);
            });
            unsafe {
                gerador
                    .saveBestRepresentationForRequest_toFileAtURL_asContentType_completionHandler(
                        pedido,
                        &endereco(destino),
                        &tipo,
                        &ao_terminar,
                    );
            }
        })
    })
}

#[expect(
    unsafe_code,
    reason = "o gerador de prévias do macOS só tem chamadas de Objective-C"
)]
pub fn pintar(origem: &Path, lado: u32, prazo: Duration) -> Result<Pintura, Falha> {
    autoreleasepool(|_| {
        esperar(&pedido(origem, lado), prazo, |gerador, pedido, avisar| {
            let ao_terminar = RcBlock::new(
                move |previa: *mut QLThumbnailRepresentation, erro: *mut NSError| {
                    let imagem = unsafe { previa.as_ref().map(|previa| previa.CGImage()) };
                    let pintura = imagem.and_then(|imagem| Pintura::em_srgb(&imagem));
                    let resposta = pintura.ok_or_else(|| {
                        Falha::SemPrevia(causa(erro).unwrap_or_else(|| "sem imagem".to_owned()))
                    });
                    let _ninguem_espera_mais = avisar.send(resposta);
                },
            );
            unsafe {
                gerador
                    .generateBestRepresentationForRequest_completionHandler(pedido, &ao_terminar);
            }
        })
    })
}

#[expect(
    unsafe_code,
    reason = "o gerador de prévias do macOS só tem chamadas de Objective-C"
)]
fn esperar<T>(
    pedido: &QLThumbnailGenerationRequest,
    prazo: Duration,
    comecar: impl FnOnce(
        &QLThumbnailGenerator,
        &QLThumbnailGenerationRequest,
        mpsc::Sender<Result<T, Falha>>,
    ),
) -> Result<T, Falha> {
    let (avisar, chegada) = mpsc::channel();
    let gerador = unsafe { QLThumbnailGenerator::sharedGenerator() }.retain();
    comecar(&gerador, pedido, avisar);
    chegada.recv_timeout(prazo).unwrap_or_else(|_| {
        unsafe { gerador.cancelRequest(pedido) };
        Err(Falha::Demorou)
    })
}

#[expect(
    unsafe_code,
    reason = "o gerador de prévias do macOS só tem chamadas de Objective-C"
)]
fn pedido(origem: &Path, lado: u32) -> Retained<QLThumbnailGenerationRequest> {
    let lado = f64::from(lado);
    unsafe {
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
    }
}

#[expect(
    unsafe_code,
    reason = "o macOS entrega o erro como um ponteiro que pode ser nulo"
)]
fn causa(erro: *mut NSError) -> Option<String> {
    unsafe { erro.as_ref() }.map(|erro| erro.localizedDescription().to_string())
}

pub(crate) fn endereco(caminho: &Path) -> Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&caminho.to_string_lossy()))
}
