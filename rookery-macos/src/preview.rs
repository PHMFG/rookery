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

use crate::{Bitmap, Failure};

const PNG_TYPE: &str = "public.png";

#[expect(
    unsafe_code,
    reason = "o gerador de prévias do macOS só tem chamadas de Objective-C"
)]
pub fn draw(
    source: &Path,
    destination: &Path,
    side: u32,
    timeout: Duration,
) -> Result<(), Failure> {
    autoreleasepool(|_| {
        let png_type = UTType::typeWithIdentifier(&NSString::from_str(PNG_TYPE))
            .ok_or_else(|| Failure::NoPreview("o sistema não conhece PNG".to_owned()))?;
        wait_for(
            &request(source, side),
            timeout,
            |generator, request, sender| {
                let on_done = RcBlock::new(move |error: *mut NSError| {
                    let reply = cause(error).map_or(Ok(()), |cause| Err(Failure::NoPreview(cause)));
                    let _nobody_is_waiting = sender.send(reply);
                });
                unsafe {
                    generator
                    .saveBestRepresentationForRequest_toFileAtURL_asContentType_completionHandler(
                        request,
                        &file_url(destination),
                        &png_type,
                        &on_done,
                    );
                }
            },
        )
    })
}

#[expect(
    unsafe_code,
    reason = "o gerador de prévias do macOS só tem chamadas de Objective-C"
)]
pub fn paint(source: &Path, side: u32, timeout: Duration) -> Result<Bitmap, Failure> {
    autoreleasepool(|_| {
        wait_for(
            &request(source, side),
            timeout,
            |generator, request, sender| {
                let on_done = RcBlock::new(
                    move |preview: *mut QLThumbnailRepresentation, error: *mut NSError| {
                        let image = unsafe { preview.as_ref().map(|preview| preview.CGImage()) };
                        let bitmap = image.and_then(|image| Bitmap::in_srgb(&image));
                        let reply = bitmap.ok_or_else(|| {
                            Failure::NoPreview(
                                cause(error).unwrap_or_else(|| "sem imagem".to_owned()),
                            )
                        });
                        let _nobody_is_waiting = sender.send(reply);
                    },
                );
                unsafe {
                    generator
                        .generateBestRepresentationForRequest_completionHandler(request, &on_done);
                }
            },
        )
    })
}

#[expect(
    unsafe_code,
    reason = "o gerador de prévias do macOS só tem chamadas de Objective-C"
)]
fn wait_for<T>(
    request: &QLThumbnailGenerationRequest,
    timeout: Duration,
    start: impl FnOnce(
        &QLThumbnailGenerator,
        &QLThumbnailGenerationRequest,
        mpsc::Sender<Result<T, Failure>>,
    ),
) -> Result<T, Failure> {
    let (sender, receiver) = mpsc::channel();
    let generator = unsafe { QLThumbnailGenerator::sharedGenerator() }.retain();
    start(&generator, request, sender);
    receiver.recv_timeout(timeout).unwrap_or_else(|_| {
        unsafe { generator.cancelRequest(request) };
        Err(Failure::TimedOut)
    })
}

#[expect(
    unsafe_code,
    reason = "o gerador de prévias do macOS só tem chamadas de Objective-C"
)]
fn request(source: &Path, side: u32) -> Retained<QLThumbnailGenerationRequest> {
    let side = f64::from(side);
    unsafe {
        QLThumbnailGenerationRequest::initWithFileAtURL_size_scale_representationTypes(
            QLThumbnailGenerationRequest::alloc(),
            &file_url(source),
            CGSize {
                width: side,
                height: side,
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
fn cause(error: *mut NSError) -> Option<String> {
    unsafe { error.as_ref() }.map(|error| error.localizedDescription().to_string())
}

pub(crate) fn file_url(path: &Path) -> Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()))
}
