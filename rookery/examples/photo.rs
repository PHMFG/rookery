#[path = "album.rs"]
#[expect(dead_code, reason = "a foto não passa pela janela do album")]
mod album;

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui::{AnyWindowHandle, HeadlessAppContext, px, size};
use rookery::tokens::{Brand, ColorMode};
use rookery::ui::{Movimento, iniciar, trocar_modo, trocar_movimento};

const VOLTAS: usize = 60;
const ESPERA: Duration = Duration::from_millis(5);
const PASSO: Duration = Duration::from_millis(100);

fn assentar(janela: AnyWindowHandle, cx: &mut HeadlessAppContext) -> Result<(), Box<dyn Error>> {
    for _ in 0..VOLTAS {
        cx.run_until_parked();
        std::thread::sleep(ESPERA);
        cx.advance_clock(PASSO);
        cx.update_window(janela, |_, janela, _| janela.refresh())?;
    }
    cx.run_until_parked();
    Ok(())
}

fn fotografar(biblioteca: PathBuf, fotos: PathBuf, saida: &str) -> Result<(), Box<dyn Error>> {
    let letras = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(letras, Arc::new(()), || {
        gpui_platform::current_headless_renderer()
    });
    cx.allow_parking();
    cx.update(|cx| iniciar(cx, Brand::NEUTRAL, ColorMode::Light))?;
    cx.update(|cx| trocar_movimento(cx, Movimento::Reduzido));
    let janela = cx
        .open_window(size(px(1200.0), px(760.0)), |janela, cx| {
            album::raiz(biblioteca, fotos, janela, cx)
        })?
        .into();
    for (modo, nome) in [(ColorMode::Light, "claro"), (ColorMode::Dark, "escuro")] {
        cx.update(|cx| trocar_modo(cx, modo));
        assentar(janela, &mut cx)?;
        cx.capture_screenshot(janela)?
            .save(format!("{saida}-{nome}.png"))?;
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let caminhos: Vec<String> = std::env::args().skip(1).collect();
    let [biblioteca, fotos, saida] = caminhos.as_slice() else {
        return Err("use: foto BIBLIOTECA FOTOS SAIDA".into());
    };
    fotografar(biblioteca.into(), fotos.into(), saida)
}
