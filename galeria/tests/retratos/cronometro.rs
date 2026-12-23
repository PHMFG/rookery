use std::time::{Duration, Instant};

use gpui::{
    AnyWindowHandle, AppContext, Context, Entity, HeadlessAppContext, IntoElement, ParentElement,
    Render, Styled, Window, div, px, size,
};
use rookery_tokens::{Marca, Modo, tempo};
use rookery_ui::{
    Botao, Chao, Mosaico, Movimento, Palco, Vista, iniciar, trocar_modo, trocar_movimento,
};

use crate::movimentos::fotos::Aves;
use crate::sem_janela;

const LARGURA: f32 = 1280.0;
const ALTURA: f32 = 800.0;
const ITENS: usize = 100_000;

struct Tela {
    mosaico: Entity<Mosaico>,
}

impl Render for Tela {
    fn render(&mut self, _janela: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let barra = (0..12_usize).map(|botao| Botao::novo(("botao", botao), "Exportar"));
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .child(Chao::novo(|tema| tema.fundo.painel))
            .child(div().flex().flex_none().children(barra))
            .child(div().flex_1().min_h_0().child(self.mosaico.clone()))
    }
}

struct Prova<'a> {
    cx: &'a mut HeadlessAppContext,
    janela: AnyWindowHandle,
}

impl Prova<'_> {
    fn quadro(&mut self) -> Duration {
        self.cx.advance_clock(tempo::BATIDA);
        let inicio = Instant::now();
        self.cx
            .update_window(self.janela, |_, janela, cx| {
                janela.simulate_next_frame(cx);
                janela.refresh();
            })
            .expect("a janela sem tela está aberta");
        inicio.elapsed()
    }

    fn medir(&mut self, nome: &str, batidas: usize) {
        let mut tempos: Vec<f64> = (0..batidas)
            .map(|_| self.quadro().as_secs_f64() * 1000.0)
            .collect();
        tempos.sort_by(f64::total_cmp);
        let ultimo = tempos.len() - 1;
        println!(
            "{nome}: {} quadros, meio {:.2} ms, pior {:.2} ms",
            tempos.len(),
            tempos[tempos.len() / 2],
            tempos[ultimo]
        );
    }
}

fn ler_o_ajuste(cx: &mut HeadlessAppContext) {
    let vezes = 1000;
    let inicio = Instant::now();
    cx.update(|cx| {
        for _ in 0..vezes {
            trocar_movimento(cx, Movimento::DoSistema);
        }
        trocar_movimento(cx, Movimento::Completo);
    });
    let micros = inicio.elapsed().as_secs_f64() * 1e6 / f64::from(vezes);
    println!("ler o ajuste do sistema: {micros:.2} µs por vez");
}

pub(crate) fn cronometrar() {
    let mut cx = sem_janela();
    cx.update(|cx| {
        iniciar(cx, Marca::NEUTRA, Modo::Claro).expect("as fontes vêm no pacote");
        trocar_movimento(cx, Movimento::Completo);
    });
    let mut guardado = None;
    let janela = cx
        .open_window(size(px(LARGURA), px(ALTURA)), |janela, cx| {
            janela.activate_window();
            let mosaico = cx.new(|cx| Mosaico::novo(Aves::novas(0..ITENS), cx));
            guardado = Some(mosaico.clone());
            let tela = cx.new(|_| Tela { mosaico });
            cx.new(|cx| Palco::novo(tela, janela, cx))
        })
        .expect("a janela sem tela abre");
    let mosaico = guardado.expect("o mosaico foi montado");
    cx.run_until_parked();
    let mut prova = Prova {
        cx: &mut cx,
        janela: janela.into(),
    };
    ler_o_ajuste(prova.cx);
    prova.medir("chegada das fotos", 40);
    prova.medir("parada, redesenhando", 60);
    prova.cx.update(|cx| trocar_modo(cx, Modo::Escuro));
    prova.medir("anoitecer na janela inteira", 36);
    prova.cx.update(|cx| {
        mosaico.update(cx, |mosaico, cx| mosaico.trocar_vista(Vista::Lista, cx));
    });
    prova.medir("formação, com o cálculo de 100 mil itens", 30);
}
