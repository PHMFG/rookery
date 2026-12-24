use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{
    AppContext, Bounds, Context, Entity, Focusable, InputEvent, InteractiveElement, Modifiers,
    MouseButton, MouseDownEvent, MouseUpEvent, ParentElement, PinchEvent, Pixels, Point,
    ScrollDelta, ScrollEvent, Styled, TestAppContext, VisualTestContext, div, point, px,
};
use image::DynamicImage;
use rookery_tokens::neutral;
use rookery_ui::{Botao, EventoDoVisor, Foto, PontoDaImagem, Preso, Visor};

use crate::support::{
    Diario, arvore, clicar, clicar_em, lugar, montar, passar, quadros_pedidos, teclar,
};

const SAI_DA_MEMORIA: Duration = Duration::from_secs(3);
const MARCADO: PontoDaImagem = PontoDaImagem { x: 0.3, y: 0.6 };

struct Prova<'a> {
    visor: Entity<Visor>,
    fatos: Diario,
    aberturas: Arc<AtomicUsize>,
    cx: &'a mut VisualTestContext,
}

impl Prova<'_> {
    fn mudar(&mut self, mudanca: impl FnOnce(&mut Visor, &mut Context<Visor>)) {
        self.cx.update(|_, cx| self.visor.update(cx, mudanca));
        self.cx.run_until_parked();
    }

    fn zoom(&mut self) -> f32 {
        let zoom = self.cx.update(|_, cx| self.visor.read(cx).zoom());
        zoom.expect("a imagem já abriu")
    }

    fn na_tela(&mut self, ponto: PontoDaImagem) -> Point<Pixels> {
        let lugar = self.cx.update(|_, cx| self.visor.read(cx).na_tela(ponto));
        lugar.expect("o visor já foi desenhado")
    }

    fn na_imagem(&mut self, ponto: Point<Pixels>) -> Option<PontoDaImagem> {
        self.cx.update(|_, cx| self.visor.read(cx).na_imagem(ponto))
    }

    fn area(&mut self) -> Bounds<Pixels> {
        lugar(self.cx, "visor")
    }

    fn aberturas(&self) -> usize {
        self.aberturas.load(Ordering::Relaxed)
    }

    fn arrastar(&mut self, de: Point<Pixels>, passo: Point<Pixels>) {
        let modificadores = Modifiers::default();
        self.cx
            .simulate_mouse_down(de, MouseButton::Left, modificadores);
        self.cx
            .simulate_mouse_move(de + passo, MouseButton::Left, modificadores);
        self.cx
            .simulate_mouse_up(de + passo, MouseButton::Left, modificadores);
        self.cx.run_until_parked();
    }
}

fn provar(cx: &mut TestAppContext, largura: u32, altura: u32) -> Prova<'_> {
    provar_com(cx, altura as f32 / largura as f32, move || {
        Some(DynamicImage::new_rgb8(largura, altura))
    })
}

fn provar_com(
    cx: &mut TestAppContext,
    proporcao: f32,
    abrir: impl Fn() -> Option<DynamicImage> + Send + Sync + 'static,
) -> Prova<'_> {
    let (fatos, aberturas) = (Diario::default(), Arc::new(AtomicUsize::new(0)));
    let (anotados, contadas) = (fatos.clone(), Arc::clone(&aberturas));
    let mut guardado = None;
    let cx = montar(cx, |janela, cx| {
        let cliques = anotados.clone();
        let visor = cx.new(|cx| {
            let mut visor = Visor::novo(cx).prender(move |_| {
                let marca = Botao::novo("marca", "1").ao_clicar(cliques.ao_clicar("marca"));
                let marca = div().debug_selector(|| "marca".into()).child(marca);
                vec![Preso::novo(MARCADO, marca)]
            });
            let foto = Foto::nova("gralha", neutral::N300, Bounds::default(), proporcao);
            let abrir = move || {
                contadas.fetch_add(1, Ordering::Relaxed);
                abrir()
            };
            visor.mostrar(foto, abrir, cx);
            visor
        });
        let eventos = anotados.clone();
        cx.subscribe(&visor, move |_, evento, _| match evento {
            EventoDoVisor::Clicou(ponto) => {
                eventos.anotar(format!("clicou {:.2} {:.2}", ponto.x, ponto.y));
            }
            EventoDoVisor::NaoAbriu => eventos.anotar("não abriu"),
        })
        .detach();
        visor.focus_handle(cx).focus(janela, cx);
        guardado = Some(visor.clone());
        Box::new(move |_, _| {
            let teclas = anotados.clone();
            div()
                .debug_selector(|| "visor".into())
                .w(px(600.0))
                .h(px(400.0))
                .on_key_down(move |evento, _, _| {
                    teclas.anotar(format!("tecla {}", evento.keystroke.key));
                })
                .child(visor.clone())
        })
    });
    cx.run_until_parked();
    Prova {
        visor: guardado.expect("o visor foi montado"),
        fatos,
        aberturas,
        cx,
    }
}

fn perto(um: Point<Pixels>, outro: Point<Pixels>) -> bool {
    let desvio = um - outro;
    desvio.x.abs() <= px(1.0) && desvio.y.abs() <= px(1.0)
}

#[gpui::test]
fn abre_inteira_e_chega_ao_tamanho_real(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 3000, 2000);
    let area = prova.area();
    let [canto, outro] = [(0.0, 0.0), (1.0, 1.0)].map(|(x, y)| PontoDaImagem { x, y });
    assert!(perto(prova.na_tela(canto), area.origin));
    assert!(perto(prova.na_tela(outro), area.bottom_right()));
    teclar(prova.cx, "0");
    assert_eq!(prova.zoom(), 1.0);
    let escala = prova.cx.update(|janela, _| janela.scale_factor());
    let largura = prova.na_tela(outro).x - prova.na_tela(canto).x;
    assert!((f32::from(largura) * escala - 3000.0).abs() < 0.1);
}

#[gpui::test]
fn o_que_esta_preso_a_um_ponto_fica_nele_com_qualquer_zoom(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 3000, 2000);
    let area = prova.area();
    let mut zooms = Vec::new();
    let mouse = prova.na_tela(MARCADO) + point(px(20.0), px(-15.0));
    for delta in [0.0, 0.3, 0.8, 1.5, -0.4] {
        prova.cx.simulate_event(PinchEvent {
            position: mouse,
            delta,
            ..PinchEvent::default()
        });
        prova.cx.run_until_parked();
        let (ponto, marca) = (prova.na_tela(MARCADO), lugar(prova.cx, "marca").center());
        assert!(area.contains(&ponto) && perto(ponto, marca), "{ponto:?}");
        zooms.push(prova.zoom());
    }
    zooms.dedup();
    assert_eq!(zooms.len(), 5, "{zooms:?}");
    let antes = prova.na_tela(MARCADO);
    let passo = point(px(-30.0), px(10.0));
    prova.arrastar(area.center(), passo);
    assert!(perto(prova.na_tela(MARCADO), antes + passo));
    assert!(perto(lugar(prova.cx, "marca").center(), antes + passo));
}

#[gpui::test]
fn aproximar_deixa_parado_o_ponto_debaixo_do_mouse(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 3000, 2000);
    let mouse = prova.area().origin + point(px(200.0), px(150.0));
    let marcado = prova.na_imagem(mouse).expect("o mouse está na imagem");
    prova.cx.simulate_event(PinchEvent {
        position: mouse,
        delta: 0.7,
        ..PinchEvent::default()
    });
    assert!(perto(prova.na_tela(marcado), mouse));
    let antes = prova.zoom();
    prova.cx.simulate_event(ScrollEvent {
        position: mouse,
        delta: ScrollDelta::Pixels(point(px(0.0), px(60.0))),
        modifiers: Modifiers::command(),
        ..ScrollEvent::default()
    });
    assert!(prova.zoom() > antes);
    assert!(perto(prova.na_tela(marcado), mouse));
    let ponto = prova.na_tela(marcado);
    prova.cx.simulate_event(ScrollEvent {
        position: mouse,
        delta: ScrollDelta::Pixels(point(px(-12.0), px(-20.0))),
        ..ScrollEvent::default()
    });
    assert!(perto(
        prova.na_tela(marcado),
        ponto + point(px(-12.0), px(-20.0))
    ));
}

#[gpui::test]
fn clique_diz_o_ponto_arrasto_nao_e_clique_e_o_duplo_alterna(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 3000, 2000);
    let ponto = prova.area().origin + point(px(150.0), px(100.0));
    clicar_em(prova.cx, ponto, 1);
    assert_eq!(prova.fatos.fatos(), ["clicou 0.25 0.25"]);
    clicar_em(prova.cx, ponto, 2);
    assert_eq!(prova.zoom(), 1.0);
    let quarto = PontoDaImagem { x: 0.25, y: 0.25 };
    assert!(perto(prova.na_tela(quarto), ponto));
    let antes = prova.fatos.fatos();
    prova.arrastar(ponto, point(px(40.0), px(5.0)));
    assert_eq!(prova.fatos.fatos(), antes);
    clicar_em(prova.cx, ponto, 2);
    assert!(prova.zoom() < 1.0);
}

#[gpui::test]
fn clicar_no_que_esta_preso_nao_clica_na_imagem_nem_arrasta(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 3000, 2000);
    teclar(prova.cx, "=");
    clicar(prova.cx, "marca");
    assert_eq!(prova.fatos.fatos(), ["marca"]);
    let (antes, marca) = (prova.na_tela(MARCADO), lugar(prova.cx, "marca").center());
    prova.arrastar(marca, point(px(50.0), px(0.0)));
    assert_eq!(prova.na_tela(MARCADO), antes);
}

#[gpui::test]
fn tudo_pelo_teclado_e_a_seta_sobra_para_o_app_com_a_imagem_inteira(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 3000, 2000);
    let inteira = prova.zoom();
    teclar(prova.cx, "right");
    assert_eq!(prova.fatos.fatos(), ["tecla right"]);
    teclar(prova.cx, "cmd-=");
    assert!(prova.zoom() > inteira);
    let antes = prova.na_tela(MARCADO);
    teclar(prova.cx, "right down");
    let andou = prova.na_tela(MARCADO) - antes;
    assert!(andou.x < px(0.0) && andou.y < px(0.0));
    assert_eq!(prova.fatos.fatos().len(), 1);
    teclar(prova.cx, "cmd-0 -");
    assert!(prova.zoom() < 1.0);
    teclar(prova.cx, "cmd-9");
    assert_eq!(prova.zoom(), inteira);
    teclar(prova.cx, "space enter");
    assert_eq!(prova.fatos.fatos()[1..], ["tecla space", "tecla enter"]);
}

#[gpui::test]
fn a_imagem_inteira_so_e_aberta_de_novo_quando_o_zoom_pede(cx: &mut TestAppContext) {
    let prova = provar(cx, 5000, 3000);
    assert_eq!(prova.aberturas(), 1);
    passar(prova.cx, SAI_DA_MEMORIA);
    teclar(prova.cx, "0");
    assert_eq!(prova.aberturas(), 2);
    teclar(prova.cx, "right right = -");
    passar(prova.cx, SAI_DA_MEMORIA);
    teclar(prova.cx, "right 9 0 9 0 9 0 9");
    assert_eq!(prova.aberturas(), 2, "ainda está na memória");
    passar(prova.cx, SAI_DA_MEMORIA);
    teclar(prova.cx, "0");
    assert_eq!(prova.aberturas(), 3);
    let pequena = provar(cx, 1200, 800);
    teclar(pequena.cx, "0 = = 9");
    assert_eq!(pequena.aberturas(), 1, "a pequena já está inteira na tela");
}

#[gpui::test]
fn imagem_que_nao_abre_avisa_e_mostra_o_que_ja_havia(cx: &mut TestAppContext) {
    let mut prova = provar_com(cx, 0.5, || None);
    assert_eq!(prova.fatos.fatos(), ["não abriu"]);
    assert_eq!(prova.cx.update(|_, cx| prova.visor.read(cx).zoom()), None);
    let meio = PontoDaImagem { x: 0.5, y: 0.5 };
    let area = prova.area();
    assert!(perto(prova.na_tela(meio), area.center()));
    teclar(prova.cx, "=");
    assert!(perto(prova.na_tela(meio), area.center()));
}

#[gpui::test]
fn o_leitor_de_tela_diz_o_zoom_e_a_tela_parada_nao_pede_quadros(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 3000, 2000);
    teclar(prova.cx, "0");
    let descricao = arvore(prova.cx)
        .no("Image", "gralha")
        .descricao()
        .to_owned();
    assert_eq!(descricao, "Zoom de 100%");
    assert_eq!(quadros_pedidos(prova.cx), 0);
    prova.mudar(|visor, cx| visor.tirar(cx));
    assert_eq!(prova.cx.update(|_, cx| prova.visor.read(cx).zoom()), None);
}

#[gpui::test]
fn trocar_de_imagem_volta_a_mostrar_a_inteira(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 3000, 2000);
    teclar(prova.cx, "0 right");
    prova.mudar(|visor, cx| {
        let foto = Foto::nova("tuiuiú", neutral::N300, Bounds::default(), 2.0);
        visor.mostrar(foto, || Some(DynamicImage::new_rgba8(1000, 2000)), cx);
    });
    let (area, meio) = (prova.area(), PontoDaImagem { x: 0.5, y: 0.5 });
    assert!(perto(prova.na_tela(meio), area.center()));
    let topo = prova.na_tela(PontoDaImagem { x: 0.5, y: 0.0 });
    assert!((topo.y - area.top()).abs() <= px(1.0));
    assert!(arvore(prova.cx).achar("Image", "tuiuiú").is_some());
}

#[gpui::test]
fn o_deslizante_anda_junto_com_o_zoom(cx: &mut TestAppContext) {
    let mut guardado = None;
    let cx = montar(cx, |_, cx| {
        let visor = cx.new(|cx| {
            let mut visor = Visor::novo(cx);
            let foto = Foto::nova("gralha", neutral::N300, Bounds::default(), 0.5);
            visor.mostrar(foto, || Some(DynamicImage::new_rgb8(4000, 2000)), cx);
            visor
        });
        guardado = Some(visor.clone());
        Box::new(move |_, cx| {
            div()
                .w(px(500.0))
                .child(Visor::deslizante(&visor, cx))
                .child(div().h(px(300.0)).child(visor.clone()))
        })
    });
    let visor = guardado.expect("o visor foi montado");
    cx.run_until_parked();
    let valor = |cx: &mut VisualTestContext| arvore(cx).no("Slider", "Zoom").valor().to_owned();
    let inteira = valor(cx);
    teclar(cx, "tab end");
    assert_eq!(valor(cx), "400%");
    let zoom = cx.update(|_, cx| visor.read(cx).zoom());
    assert!(zoom.is_some_and(|zoom| (zoom - 4.0).abs() < 1e-3));
    teclar(cx, "home");
    assert_eq!(valor(cx), inteira);
}

#[gpui::test]
fn apertar_e_soltar_antes_do_quadro_seguinte_tambem_e_clique(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 3000, 2000);
    let position = prova.area().origin + point(px(150.0), px(100.0));
    prova.cx.update(|janela, cx| {
        let apertou = MouseDownEvent {
            position,
            button: MouseButton::Left,
            click_count: 1,
            ..MouseDownEvent::default()
        };
        let soltou = MouseUpEvent {
            position,
            button: MouseButton::Left,
            click_count: 1,
            ..MouseUpEvent::default()
        };
        janela.dispatch_event(apertou.to_platform_input(), cx);
        janela.dispatch_event(soltou.to_platform_input(), cx);
    });
    prova.cx.run_until_parked();
    assert_eq!(prova.fatos.fatos(), ["clicou 0.25 0.25"]);
}

#[gpui::test]
fn passar_depressa_pelas_imagens_le_uma_por_vez_e_so_a_ultima(cx: &mut TestAppContext) {
    let prova = provar(cx, 3000, 2000);
    let lidas = Arc::new(Mutex::new(Vec::new()));
    for nome in ["primeira", "segunda", "terceira", "quarta"] {
        let anotadas = Arc::clone(&lidas);
        prova.cx.update(|_, cx| {
            prova.visor.update(cx, |visor, cx| {
                let foto = Foto::nova(nome, neutral::N300, Bounds::default(), 0.5);
                let abrir = move || {
                    anotadas.lock().ok()?.push(nome);
                    Some(DynamicImage::new_rgb8(4000, 2000))
                };
                visor.mostrar(foto, abrir, cx);
            });
        });
    }
    prova.cx.run_until_parked();
    assert_eq!(*lidas.lock().unwrap(), ["primeira", "quarta"]);
    assert!(arvore(prova.cx).achar("Image", "quarta").is_some());
    assert!(
        prova
            .cx
            .update(|_, cx| prova.visor.read(cx).zoom())
            .is_some()
    );
}

#[gpui::test]
fn imagem_menor_que_o_espaco_tambem_chega_ao_tamanho_real(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 300, 200);
    let inteira = prova.zoom();
    assert!(inteira > 1.0);
    teclar(prova.cx, "0");
    assert_eq!(prova.zoom(), 1.0);
    teclar(prova.cx, "-");
    assert_eq!(prova.zoom(), 1.0);
    teclar(prova.cx, "9");
    assert_eq!(prova.zoom(), inteira);
    let meio = prova.area().center();
    clicar_em(prova.cx, meio, 2);
    assert_eq!(prova.zoom(), 1.0);
    clicar_em(prova.cx, meio, 2);
    assert_eq!(prova.zoom(), inteira);
}

#[gpui::test]
fn arquivo_trocado_por_um_menor_refaz_a_imagem(cx: &mut TestAppContext) {
    let vezes = AtomicUsize::new(0);
    let mut prova = provar_com(cx, 0.6, move || {
        let (largura, altura) = match vezes.fetch_add(1, Ordering::Relaxed) {
            0 => (9000, 5400),
            _ => (3000, 1800),
        };
        Some(DynamicImage::new_rgb8(largura, altura))
    });
    passar(prova.cx, SAI_DA_MEMORIA);
    teclar(prova.cx, "0");
    let [comeco, fim] = [0.0, 1.0].map(|x| prova.na_tela(PontoDaImagem { x, y: 0.0 }).x);
    let escala = prova.cx.update(|janela, _| janela.scale_factor());
    assert!((f32::from(fim - comeco) * escala - 3000.0).abs() < 0.1);
}

#[gpui::test]
fn foto_sem_largura_nao_derruba_a_tela(cx: &mut TestAppContext) {
    for proporcao in [f32::INFINITY, f32::NAN, 0.0, -1.0] {
        let mut prova = provar_com(cx, proporcao, || Some(DynamicImage::new_rgb8(30, 20)));
        assert!(prova.zoom() > 0.0);
    }
}
