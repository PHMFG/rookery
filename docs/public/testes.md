Como testar um app sem abrir janela: apertar as teclas, ler o que está na tela e tirar uma foto.

O código que compila ainda pode estar errado na tela. Escreva um teste para cada coisa que a pessoa faz e olhe uma foto de cada tela, no claro e no escuro.

```toml
[dev-dependencies]
gpui = { version = "=0.3.0", features = ["test-support"] }
gpui_platform = { version = "=0.3.0", features = ["test-support"] }
image = { version = "0.25", default-features = false, features = ["png"] }
serde_json = "1"
tempfile = "3"
```

# Apertar teclas e ler a tela

Toda peça do Rookery tem papel e nome para o leitor de tela. O teste acha as peças do mesmo jeito, pelo nome, e não por posição. Cinco cuidados que não dão erro quando faltam:

- **Janela ativa:** sem `activate_window`, o Tab não anda.
- **Leitor de tela:** sem `simulate_accessibility_activation`, `debug_a11y_tree_json` não devolve nada.
- **Soltar a tecla:** Enter só aciona um botão quando a tecla sobe. `simulate_keystrokes` só aperta, então mande também o `KeyUpEvent`.
- **Tempo:** a janela de teste não desenha sozinha. `advance_clock` anda o relógio, e `refresh` pede o quadro seguinte.
- **Disco:** `allow_parking` deixa o teste esperar pelo trabalho das outras linhas.

O papel vem em inglês:

| Peça | Papel |
| :- | :- |
| `Botao`, `BotaoDeIcone`, `ItemDeNavegacao` | `Button` |
| `Campo`, `AreaDeTexto`, `CampoNumerico` | `TextInput`, `MultilineTextInput`, `NumberInput` |
| `Busca` | `SearchInput`, com o nome "Buscar" |
| `Segmentado` | `RadioGroup`, com um `RadioButton` por opção |
| `Interruptor`, `MarcaDeSelecao` | `Switch`, `CheckBox` |
| `Deslizante` | `Slider` |
| `Mosaico` | `ListBox`, com o nome "Itens", e um `ListBoxOption` por item à vista |
| `Menu` | `Menu`, com um `MenuItem` por entrada |
| `Dialogo`, `Previa` | `Dialog`. O diálogo de apagar é `AlertDialog` |
| `Aviso` | `Status`. O de erro é `Alert` |
| `Visor` | `Image` |
| `Placa` | `Banner` |
| `Moldura` | `Navigation` na barra, `Toolbar` nas ferramentas, `Main` no painel, `Complementary` no inspetor |

Um texto solto, como os do `Vazio`, é `Label`, e o que está escrito vem em `value`, não em `label`.

A árvore não vem na ordem da tela. `position_in_set` diz a posição de um item no mosaico ou de uma opção no `Segmentado` e nas `Abas`, a partir de 1. No exemplo, `nomes` usa esse número para pôr em ordem.

Clicar com o mouse na `Placa` derruba o teste, porque a GPUI não imita o arrasto da janela. A janela de teste também está sempre no claro, e o teste não consegue trocar a aparência do macOS. Teste a abertura e a escolha da pessoa, com `trocar_aspecto` ou `trocar_modo`, e veja a troca do macOS com o app aberto.

Este é `rookery/tests/screen.rs`, que testa o app do guia `exemplo.md`:

```rust,ignore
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
```

# Clicar em uma foto

O item do mosaico não é um botão: para clicar nele, pergunte ao mosaico onde está a foto. `Mosaico::foto` responde só para as que estão na tela. Este é `rookery/tests/right_click.rs`:

```rust,ignore
use std::sync::Arc;

use gpui::{
    AppContext, Context, Entity, IntoElement, Modifiers, MouseButton, ParentElement, Render,
    Styled, TestAppContext, VisualTestContext, Window, div,
};
use rookery::tokens::{Brand, ColorMode, neutral};
use rookery::ui::{Acervo, EventoDoMosaico, Mosaico, Quadro, iniciar};

struct Fotos;

impl Acervo for Fotos {
    fn total(&self) -> usize {
        3
    }

    fn quadro(&self, _: usize) -> Quadro {
        Quadro {
            largura: 4.0,
            altura: 3.0,
            cor: neutral::N300,
        }
    }

    fn miniatura(&self, _: usize) -> Option<Vec<u8>> {
        None
    }
}

struct Tela {
    mosaico: Entity<Mosaico>,
    do_menu: Vec<usize>,
}

impl Tela {
    fn nova(cx: &mut Context<Self>) -> Self {
        let mosaico = cx.new(|cx| Mosaico::novo(Arc::new(Fotos), cx));
        cx.subscribe(&mosaico, |tela, mosaico, evento, cx| {
            if let EventoDoMosaico::PediuMenu(_) = evento {
                tela.do_menu = mosaico.read(cx).selecao().indices().collect();
            }
        })
        .detach();
        Self {
            mosaico,
            do_menu: Vec::new(),
        }
    }
}

impl Render for Tela {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.mosaico.clone())
    }
}

fn clicar(
    tela: &Entity<Tela>,
    botao: MouseButton,
    teclas: Modifiers,
    foto: usize,
    cx: &mut VisualTestContext,
) {
    let foto = cx.update(|_, cx| tela.read(cx).mosaico.read(cx).foto(foto));
    let meio = foto.expect("a foto está na tela").origem().center();
    cx.simulate_mouse_down(meio, botao, teclas);
    cx.simulate_mouse_up(meio, botao, teclas);
    cx.run_until_parked();
}

#[gpui::test]
fn o_menu_vale_para_a_foto_embaixo_do_mouse_ou_para_todas_as_escolhidas(cx: &mut TestAppContext) {
    cx.update(|cx| iniciar(cx, Brand::NEUTRAL, ColorMode::Light))
        .expect("as fontes vêm no pacote");
    let (tela, cx) = cx.add_window_view(|_, cx| Tela::nova(cx));
    cx.run_until_parked();
    let comum = Modifiers::default();
    clicar(&tela, MouseButton::Left, comum, 0, cx);
    clicar(&tela, MouseButton::Left, Modifiers::command(), 1, cx);
    for (foto, do_menu) in [(1, vec![0, 1]), (2, vec![2])] {
        clicar(&tela, MouseButton::Right, comum, foto, cx);
        assert_eq!(cx.update(|_, cx| tela.read(cx).do_menu.clone()), do_menu);
    }
}
```

# Tirar uma foto

A foto sai da placa de vídeo do Mac, sem janela, com as letras e as cores de verdade. Ela não mostra os três botões da janela, que são do macOS.

Este é `rookery/examples/photo.rs`:

```rust,ignore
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
```

```bash
cargo run -p rookery --example photo -- PASTA_DA_BIBLIOTECA PASTA_DE_FOTOS SAIDA
```

`Movimento::Reduzido` faz cada mudança aparecer de uma vez, e a foto não pega nada pelo caminho. Chame `trocar_movimento` depois de `iniciar`.

A foto pede a linha principal do programa. Por isso ela é um exemplo com `main`, e não um `#[test]`.
