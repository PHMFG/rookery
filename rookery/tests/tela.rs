#[path = "../examples/album.rs"]
#[expect(dead_code, reason = "o teste abre a janela sem passar pelo main")]
mod album;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui::{KeyUpEvent, Keystroke, TestAppContext, VisualTestContext};
use image::{Rgb, RgbImage};
use rookery::store::{Autor, Avaliacao, Biblioteca, Consulta, Leitor};
use serde_json::Value;

const LIMITE: Duration = Duration::from_secs(10);
const MAIS_PARADAS: usize = 40;

struct Prova {
    cx: VisualTestContext,
}

impl Prova {
    fn nova(cx: &mut TestAppContext) -> Self {
        cx.run_until_parked();
        let mut cx = VisualTestContext::from_window(cx.windows()[0], cx);
        cx.update(|janela, _| janela.activate_window());
        cx.simulate_accessibility_activation();
        Self { cx }
    }

    fn arvore(&mut self) -> Value {
        self.cx.run_until_parked();
        let escrita = self
            .cx
            .update(|janela, _| janela.debug_a11y_tree_json())
            .expect("o leitor de tela está ligado");
        serde_json::from_str(&escrita).expect("a GPUI escreve JSON")
    }

    fn nomes(&mut self, papel: &str) -> Vec<String> {
        let arvore = self.arvore();
        let nos = arvore["nodes"].as_object().into_iter();
        let mut achados: Vec<&Value> = nos
            .flat_map(|nos| nos.values())
            .map(|no| &no["aria"])
            .filter(|aria| aria["role"] == papel)
            .collect();
        achados.sort_by_key(|aria| aria["position_in_set"].as_u64());
        achados
            .into_iter()
            .filter_map(|aria| aria["label"].as_str().map(str::to_owned))
            .collect()
    }

    fn em_foco(&mut self) -> Option<String> {
        let arvore = self.arvore();
        let foco = arvore["gpui_focus"].as_str()?;
        let nome = arvore["nodes"][foco]["aria"]["label"].as_str()?;
        Some(nome.to_owned())
    }

    fn ir_ate(&mut self, nome: &str) {
        let mut paradas = 0;
        while self.em_foco().as_deref() != Some(nome) {
            paradas += 1;
            assert!(paradas < MAIS_PARADAS, "o Tab não chegou em {nome}");
            self.teclar("tab");
        }
    }

    fn teclar(&mut self, tecla: &'static str) {
        self.cx.simulate_keystrokes(tecla);
        self.cx.simulate_event(KeyUpEvent {
            keystroke: Keystroke::parse(tecla).expect("a tecla existe"),
        });
    }

    fn esperar(&mut self, o_que: &str, pronto: impl Fn(&mut Self) -> bool) {
        let fim = Instant::now() + LIMITE;
        while !pronto(self) {
            assert!(Instant::now() < fim, "demorou: {o_que}");
            std::thread::sleep(Duration::from_millis(5));
            self.cx.executor().advance_clock(Duration::from_millis(100));
            self.cx.update(|janela, _| janela.refresh());
        }
    }

    fn esperar_fotos(&mut self, quantas: usize) {
        self.esperar("as fotos", |prova| {
            prova.nomes("ListBoxOption").len() == quantas
        });
    }
}

fn album_com_duas_fotos(cx: &mut TestAppContext, pasta: &Path) -> (Prova, PathBuf) {
    let (biblioteca, fotos) = (pasta.join("biblioteca"), pasta.join("fotos"));
    std::fs::create_dir(&fotos).expect("a pasta temporária aceita escrita");
    for (nome, cor) in [("gralha", [58, 95, 138]), ("pega", [176, 138, 60])] {
        RgbImage::from_pixel(64, 48, Rgb(cor))
            .save(fotos.join(format!("{nome}.png")))
            .expect("a pasta temporária aceita escrita");
    }
    cx.executor().allow_parking();
    cx.update(|cx| album::abrir(biblioteca.clone(), fotos, cx));
    let mut prova = Prova::nova(cx);
    prova.esperar_fotos(2);
    (prova, biblioteca)
}

fn dar_nota_por_fora(biblioteca: &Path) {
    let leitor = Leitor::abrir(biblioteca).expect("o album criou a biblioteca");
    let itens = leitor
        .identificadores(&Consulta::default())
        .expect("a biblioteca abre");
    Biblioteca::abrir(biblioteca, Autor::tela("album"))
        .and_then(|mut biblioteca| biblioteca.avaliar(&itens, Avaliacao::MAIOR))
        .expect("a nota é gravada");
}

#[gpui::test]
fn a_busca_deixa_so_o_que_combina(cx: &mut TestAppContext) {
    let pasta = tempfile::tempdir().expect("a pasta temporária aceita escrita");
    let (mut prova, _) = album_com_duas_fotos(cx, pasta.path());
    prova.ir_ate("Buscar");
    prova.cx.simulate_input("gralha");
    prova.esperar_fotos(1);
}

#[gpui::test]
fn desfazer_traz_da_lixeira_mesmo_com_outra_mudanca_no_meio(cx: &mut TestAppContext) {
    let pasta = tempfile::tempdir().expect("a pasta temporária aceita escrita");
    let (mut prova, biblioteca) = album_com_duas_fotos(cx, pasta.path());
    prova.ir_ate("Itens");
    prova.teclar("home");
    prova.ir_ate("Mandar para a lixeira");
    prova.teclar("enter");
    prova.esperar_fotos(1);
    dar_nota_por_fora(&biblioteca);
    prova.ir_ate("Desfazer");
    prova.teclar("enter");
    prova.esperar_fotos(2);
}

#[gpui::test]
fn o_atalho_da_busca_funciona_depois_da_lixeira(cx: &mut TestAppContext) {
    let pasta = tempfile::tempdir().expect("a pasta temporária aceita escrita");
    let (mut prova, _) = album_com_duas_fotos(cx, pasta.path());
    prova.ir_ate("Itens");
    prova.teclar("home");
    prova.ir_ate("Mandar para a lixeira");
    prova.teclar("enter");
    prova.esperar_fotos(1);
    prova.teclar("cmd-f");
    assert_eq!(prova.em_foco().as_deref(), Some("Buscar"));
}

#[gpui::test]
fn a_escolha_continua_quando_a_lista_e_lida_de_novo(cx: &mut TestAppContext) {
    let pasta = tempfile::tempdir().expect("a pasta temporária aceita escrita");
    let (mut prova, _) = album_com_duas_fotos(cx, pasta.path());
    prova.ir_ate("Buscar");
    prova.cx.simulate_input("gralha");
    prova.esperar_fotos(1);
    prova.ir_ate("Itens");
    prova.teclar("home");
    prova.ir_ate("Buscar");
    prova.teclar("cmd-a");
    prova.teclar("backspace");
    prova.esperar_fotos(2);
    prova.ir_ate("Mandar para a lixeira");
    prova.teclar("enter");
    prova.esperar_fotos(1);
    assert_eq!(prova.nomes("ListBoxOption"), ["pega.png"]);
}

#[gpui::test]
fn a_tela_mostra_o_que_outro_programa_gravou(cx: &mut TestAppContext) {
    let pasta = tempfile::tempdir().expect("a pasta temporária aceita escrita");
    let (mut prova, biblioteca) = album_com_duas_fotos(cx, pasta.path());
    let itens = Leitor::abrir(&biblioteca)
        .and_then(|leitor| leitor.identificadores(&Consulta::default()))
        .expect("a biblioteca abre");
    Biblioteca::abrir(&biblioteca, Autor::terminal("outro"))
        .and_then(|mut outro| outro.mandar_para_lixeira(&itens[..1]))
        .expect("o outro programa grava");
    prova.ir_ate("Buscar");
    prova.cx.simulate_input("png");
    prova.esperar_fotos(1);
}
