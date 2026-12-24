use std::process::Command;
use std::time::{Duration, Instant};

use gpui::{
    AnyWindowHandle, AppContext, Context, Entity, HeadlessAppContext, IntoElement, ParentElement,
    Render, Styled, Window, div, px, size,
};
use rookery_tokens::{Brand, ColorMode, duration};
use rookery_ui::{
    Botao, Chao, Mosaico, Movimento, Palco, Vista, iniciar, trocar_modo, trocar_movimento,
};

use crate::badges::{ComSelos, colunas};
use crate::motions::photos::Aves;
use crate::sem_janela;

const LARGURA: f32 = 1280.0;
const ALTURA: f32 = 800.0;
const ITENS: usize = 100_000;
const QUADROS_ROLANDO: usize = 240;
const TROCAS: usize = 21;
const PASSO_DA_ROLAGEM: f64 = 100.0;
const MEGA: f64 = 1024.0 * 1024.0;
const VISTAS: [(Vista, &str); 3] = [
    (Vista::Mosaico, "mosaico"),
    (Vista::Grade, "grade"),
    (Vista::Lista, "lista"),
];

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
            .child(Chao::novo(|tema| tema.background.panel))
            .child(div().flex().flex_none().children(barra))
            .child(div().flex_1().min_h_0().child(self.mosaico.clone()))
    }
}

pub(crate) struct Prova<'a> {
    pub cx: &'a mut HeadlessAppContext,
    pub janela: AnyWindowHandle,
}

impl Prova<'_> {
    fn quadro(&mut self) -> Duration {
        self.cx.advance_clock(duration::BEAT);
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
        self.medir_mudando(nome, batidas, |_| {});
    }

    fn rolar(&mut self, nome: &str, mosaico: &Entity<Mosaico>) {
        let mosaico = mosaico.clone();
        self.medir_mudando(&format!("{nome}: rolando"), QUADROS_ROLANDO, move |cx| {
            cx.update(|cx| {
                mosaico.update(cx, |mosaico, cx| {
                    mosaico.rolar_ate(mosaico.rolagem() + PASSO_DA_ROLAGEM, cx);
                });
            });
        });
    }

    pub fn medir_mudando(
        &mut self,
        nome: &str,
        batidas: usize,
        mut mudar: impl FnMut(&mut HeadlessAppContext),
    ) {
        let mut tempos: Vec<f64> = (0..batidas)
            .map(|_| {
                let inicio = Instant::now();
                mudar(self.cx);
                let mudanca = inicio.elapsed();
                let quadro = self.quadro();
                self.cx.run_until_parked();
                (mudanca + quadro).as_secs_f64() * 1000.0
            })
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

pub(crate) fn memoria() -> Option<f64> {
    let saida = Command::new("/usr/bin/footprint")
        .args(["--format", "bytes", &std::process::id().to_string()])
        .output()
        .ok()?;
    let texto = String::from_utf8_lossy(&saida.stdout).into_owned();
    let (_, resto) = texto.split_once("phys_footprint:")?;
    let bytes: f64 = resto.split_whitespace().next()?.parse().ok()?;
    Some(bytes / MEGA)
}

fn rolar_com_selos(prova: &mut Prova, mosaico: &Entity<Mosaico>) {
    prova
        .cx
        .update_window(prova.janela, |_, janela, cx| {
            mosaico.update(cx, |mosaico, cx| {
                mosaico.trocar_vista(Vista::Mosaico, cx);
                mosaico.trocar_acervo(ComSelos::novas(ITENS), janela, cx);
                mosaico.rolar_ate(0.0, cx);
            });
        })
        .expect("a janela sem tela está aberta");
    prova.cx.run_until_parked();
    prova.rolar("mosaico com selos", mosaico);
}

fn rolar_em_colunas(prova: &mut Prova, mosaico: &Entity<Mosaico>) {
    prova.cx.update(|cx| {
        mosaico.update(cx, |mosaico, cx| {
            mosaico.mostrar_colunas(colunas(), cx);
            mosaico.trocar_vista(Vista::Lista, cx);
        });
    });
    prova.cx.run_until_parked();
    prova.rolar("lista com quatro colunas", mosaico);
    println!(
        "lista com quatro colunas: {:.1} MB",
        memoria().unwrap_or_default()
    );
}

fn rolar_cada_vista(prova: &mut Prova, mosaico: &Entity<Mosaico>) {
    prova
        .cx
        .update(|cx| trocar_movimento(cx, Movimento::Reduzido));
    for (vista, nome) in VISTAS {
        prova.cx.update(|cx| {
            mosaico.update(cx, |mosaico, cx| mosaico.rolar_ate(0.0, cx));
        });
        let outra = match vista {
            Vista::Lista => Vista::Mosaico,
            _ => Vista::Lista,
        };
        let (trocado, mut esta) = (mosaico.clone(), false);
        prova.medir_mudando(&format!("{nome}: troca de vista"), TROCAS, move |cx| {
            esta = !esta;
            let nova = if esta { vista } else { outra };
            cx.update(|cx| trocado.update(cx, |mosaico, cx| mosaico.trocar_vista(nova, cx)));
        });
        prova.rolar(nome, mosaico);
        let contagem = prova.cx.update(|cx| mosaico.read(cx).contagem());
        println!(
            "{nome}: {:.1} MB, {} itens na tela, {} miniaturas abertas",
            memoria().unwrap_or_default(),
            contagem.visiveis,
            contagem.na_memoria
        );
    }
}

pub(crate) fn cronometrar() {
    let mut cx = sem_janela();
    cx.update(|cx| {
        iniciar(cx, Brand::NEUTRAL, ColorMode::Light).expect("as fontes vêm no pacote");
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
    prova.cx.update(|cx| trocar_modo(cx, ColorMode::Dark));
    prova.medir("anoitecer na janela inteira", 36);
    prova.cx.update(|cx| {
        mosaico.update(cx, |mosaico, cx| mosaico.trocar_vista(Vista::Lista, cx));
    });
    prova.medir("formação, com o cálculo de 100 mil itens", 30);
    rolar_cada_vista(&mut prova, &mosaico);
    rolar_com_selos(&mut prova, &mosaico);
    rolar_em_colunas(&mut prova, &mosaico);
}
