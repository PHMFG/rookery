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
| `Button`, `IconButton`, `NavItem` | `Button` |
| `TextField`, `TextArea`, `NumberField` | `TextInput`, `MultilineTextInput`, `NumberInput` |
| `SearchBox` | `SearchInput`, com o nome "Buscar" |
| `SegmentedControl` | `RadioGroup`, com um `RadioButton` por opção |
| `Switch`, `Checkbox` | `Switch`, `CheckBox` |
| `Slider` | `Slider` |
| `Mosaic` | `ListBox`, com o nome "Itens", e um `ListBoxOption` por item à vista |
| `PopupMenu` | `PopupMenu`, com um `MenuItem` por entrada |
| `Dialog`, `Preview` | `Dialog`. O diálogo de apagar é `AlertDialog` |
| `Notice` | `Status`. O de erro é `Alert` |
| `ImageViewer` | `Image` |
| `Plate` | `Banner` |
| `WindowFrame` | `Navigation` na barra, `Toolbar` nas ferramentas, `Main` no painel, `Complementary` no inspetor |

Um texto solto, como os do `EmptyState`, é `Label`, e o que está escrito vem em `value`, não em `label`.

A árvore não vem na ordem da tela. `position_in_set` diz a posição de um item no mosaico ou de uma opção no `SegmentedControl` e nas `Tabs`, a partir de 1. No exemplo, `nomes` usa esse número para pôr em ordem.

Clicar com o mouse na `Plate` derruba o teste, porque a GPUI não imita o arrasto da janela. A janela de teste também está sempre no claro, e o teste não consegue trocar a aparência do macOS. Teste a abertura e a escolha da pessoa, com `set_appearance` ou `set_color_mode`, e veja a troca do macOS com o app aberto.

Este é `rookery/tests/screen.rs`, que testa o app do guia `example.md`:

```rust,ignore
#[path = "../examples/album.rs"]
#[expect(dead_code, reason = "o teste abre a janela sem passar pelo main")]
mod album;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui::{KeyUpEvent, Keystroke, TestAppContext, VisualTestContext};
use image::{Rgb, RgbImage};
use rookery::store::{Author, Library, Query, Rating, Reader};
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_TAB_STOPS: usize = 40;

struct Harness {
    cx: VisualTestContext,
}

impl Harness {
    fn new(cx: &mut TestAppContext) -> Self {
        cx.run_until_parked();
        let mut cx = VisualTestContext::from_window(cx.windows()[0], cx);
        cx.update(|window, _| window.activate_window());
        cx.simulate_accessibility_activation();
        Self { cx }
    }

    fn tree(&mut self) -> Value {
        self.cx.run_until_parked();
        let json = self
            .cx
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("o leitor de tela está ligado");
        serde_json::from_str(&json).expect("a GPUI escreve JSON")
    }

    fn names(&mut self, role: &str) -> Vec<String> {
        let tree = self.tree();
        let nodes = tree["nodes"].as_object().into_iter();
        let mut matches: Vec<&Value> = nodes
            .flat_map(|nodes| nodes.values())
            .map(|node| &node["aria"])
            .filter(|aria| aria["role"] == role)
            .collect();
        matches.sort_by_key(|aria| aria["position_in_set"].as_u64());
        matches
            .into_iter()
            .filter_map(|aria| aria["label"].as_str().map(str::to_owned))
            .collect()
    }

    fn focused_name(&mut self) -> Option<String> {
        let tree = self.tree();
        let focus = tree["gpui_focus"].as_str()?;
        let name = tree["nodes"][focus]["aria"]["label"].as_str()?;
        Some(name.to_owned())
    }

    fn tab_to(&mut self, name: &str) {
        let mut stops = 0;
        while self.focused_name().as_deref() != Some(name) {
            stops += 1;
            assert!(stops < MAX_TAB_STOPS, "o Tab não chegou em {name}");
            self.press_key("tab");
        }
    }

    fn press_key(&mut self, key: &'static str) {
        self.cx.simulate_keystrokes(key);
        self.cx.simulate_event(KeyUpEvent {
            keystroke: Keystroke::parse(key).expect("a tecla existe"),
        });
    }

    fn wait_for(&mut self, what: &str, is_ready: impl Fn(&mut Self) -> bool) {
        let deadline = Instant::now() + TIMEOUT;
        while !is_ready(self) {
            assert!(Instant::now() < deadline, "demorou: {what}");
            std::thread::sleep(Duration::from_millis(5));
            self.cx.executor().advance_clock(Duration::from_millis(100));
            self.cx.update(|window, _| window.refresh());
        }
    }

    fn wait_for_photos(&mut self, count: usize) {
        self.wait_for("as fotos", |harness| {
            harness.names("ListBoxOption").len() == count
        });
    }
}

fn album_with_two_photos(cx: &mut TestAppContext, folder: &Path) -> (Harness, PathBuf) {
    let (library, photos) = (folder.join("biblioteca"), folder.join("fotos"));
    std::fs::create_dir(&photos).expect("a pasta temporária aceita escrita");
    for (name, color) in [("gralha", [58, 95, 138]), ("pega", [176, 138, 60])] {
        RgbImage::from_pixel(64, 48, Rgb(color))
            .save(photos.join(format!("{name}.png")))
            .expect("a pasta temporária aceita escrita");
    }
    cx.executor().allow_parking();
    cx.update(|cx| album::open(library.clone(), photos, cx));
    let mut harness = Harness::new(cx);
    harness.wait_for_photos(2);
    (harness, library)
}

fn rate_from_outside(library: &Path) {
    let reader = Reader::open(library).expect("o album criou a biblioteca");
    let items = reader
        .item_ids(&Query::default())
        .expect("a biblioteca abre");
    Library::open(library, Author::screen("album"))
        .and_then(|mut library| library.set_rating(&items, Rating::MAX))
        .expect("a nota é gravada");
}

#[gpui::test]
fn search_leaves_only_what_matches(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().expect("a pasta temporária aceita escrita");
    let (mut harness, _) = album_with_two_photos(cx, folder.path());
    harness.tab_to("Buscar");
    harness.cx.simulate_input("gralha");
    harness.wait_for_photos(1);
}

#[gpui::test]
fn undo_restores_from_trash_even_with_another_change_in_between(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().expect("a pasta temporária aceita escrita");
    let (mut harness, library) = album_with_two_photos(cx, folder.path());
    harness.tab_to("Itens");
    harness.press_key("home");
    harness.tab_to("Mandar para a lixeira");
    harness.press_key("enter");
    harness.wait_for_photos(1);
    rate_from_outside(&library);
    harness.tab_to("Desfazer");
    harness.press_key("enter");
    harness.wait_for_photos(2);
}

#[gpui::test]
fn search_shortcut_works_after_moving_to_trash(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().expect("a pasta temporária aceita escrita");
    let (mut harness, _) = album_with_two_photos(cx, folder.path());
    harness.tab_to("Itens");
    harness.press_key("home");
    harness.tab_to("Mandar para a lixeira");
    harness.press_key("enter");
    harness.wait_for_photos(1);
    harness.press_key("cmd-f");
    assert_eq!(harness.focused_name().as_deref(), Some("Buscar"));
}

#[gpui::test]
fn selection_survives_when_the_list_is_read_again(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().expect("a pasta temporária aceita escrita");
    let (mut harness, _) = album_with_two_photos(cx, folder.path());
    harness.tab_to("Buscar");
    harness.cx.simulate_input("gralha");
    harness.wait_for_photos(1);
    harness.tab_to("Itens");
    harness.press_key("home");
    harness.tab_to("Buscar");
    harness.press_key("cmd-a");
    harness.press_key("backspace");
    harness.wait_for_photos(2);
    harness.tab_to("Mandar para a lixeira");
    harness.press_key("enter");
    harness.wait_for_photos(1);
    assert_eq!(harness.names("ListBoxOption"), ["pega.png"]);
}

#[gpui::test]
fn screen_shows_what_another_program_wrote(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().expect("a pasta temporária aceita escrita");
    let (mut harness, library) = album_with_two_photos(cx, folder.path());
    let items = Reader::open(&library)
        .and_then(|reader| reader.item_ids(&Query::default()))
        .expect("a biblioteca abre");
    Library::open(&library, Author::terminal("outro"))
        .and_then(|mut other| other.move_to_trash(&items[..1]))
        .expect("o outro programa grava");
    harness.tab_to("Buscar");
    harness.cx.simulate_input("png");
    harness.wait_for_photos(1);
}
```

# Clicar em uma foto

O item do mosaico não é um botão: para clicar nele, pergunte ao mosaico onde está a foto. `Mosaic::photo` responde só para as que estão na tela. Este é `rookery/tests/right_click.rs`:

```rust,ignore
use std::sync::Arc;

use gpui::{
    AppContext, Context, Entity, IntoElement, Modifiers, MouseButton, ParentElement, Render,
    Styled, TestAppContext, VisualTestContext, Window, div,
};
use rookery::tokens::{Brand, ColorMode, neutral};
use rookery::ui::{Mosaic, MosaicEvent, Tile, TileSource, init};

struct PhotoTiles;

impl TileSource for PhotoTiles {
    fn total(&self) -> usize {
        3
    }

    fn tile(&self, _: usize) -> Tile {
        Tile {
            width: 4.0,
            height: 3.0,
            color: neutral::N300,
        }
    }

    fn thumbnail(&self, _: usize) -> Option<Vec<u8>> {
        None
    }
}

struct Screen {
    mosaic: Entity<Mosaic>,
    menu_selection: Vec<usize>,
}

impl Screen {
    fn new(cx: &mut Context<Self>) -> Self {
        let mosaic = cx.new(|cx| Mosaic::new(Arc::new(PhotoTiles), cx));
        cx.subscribe(&mosaic, |screen, mosaic, event, cx| {
            if let MosaicEvent::MenuRequested(_) = event {
                screen.menu_selection = mosaic.read(cx).selection().indices().collect();
            }
        })
        .detach();
        Self {
            mosaic,
            menu_selection: Vec::new(),
        }
    }
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.mosaic.clone())
    }
}

fn click(
    screen: &Entity<Screen>,
    button: MouseButton,
    modifiers: Modifiers,
    photo: usize,
    cx: &mut VisualTestContext,
) {
    let photo = cx.update(|_, cx| screen.read(cx).mosaic.read(cx).photo(photo));
    let center = photo.expect("a foto está na tela").origin().center();
    cx.simulate_mouse_down(center, button, modifiers);
    cx.simulate_mouse_up(center, button, modifiers);
    cx.run_until_parked();
}

#[gpui::test]
fn menu_applies_to_the_photo_under_the_mouse_or_to_all_selected_ones(cx: &mut TestAppContext) {
    cx.update(|cx| init(cx, Brand::NEUTRAL, ColorMode::Light))
        .expect("as fontes vêm no pacote");
    let (screen, cx) = cx.add_window_view(|_, cx| Screen::new(cx));
    cx.run_until_parked();
    let plain = Modifiers::default();
    click(&screen, MouseButton::Left, plain, 0, cx);
    click(&screen, MouseButton::Left, Modifiers::command(), 1, cx);
    for (photo, menu_selection) in [(1, vec![0, 1]), (2, vec![2])] {
        click(&screen, MouseButton::Right, plain, photo, cx);
        assert_eq!(
            cx.update(|_, cx| screen.read(cx).menu_selection.clone()),
            menu_selection
        );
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
use rookery::ui::{Motion, init, set_color_mode, set_motion};

const ROUNDS: usize = 60;
const PAUSE: Duration = Duration::from_millis(5);
const STEP: Duration = Duration::from_millis(100);

fn settle(window: AnyWindowHandle, cx: &mut HeadlessAppContext) -> Result<(), Box<dyn Error>> {
    for _ in 0..ROUNDS {
        cx.run_until_parked();
        std::thread::sleep(PAUSE);
        cx.advance_clock(STEP);
        cx.update_window(window, |_, window, _| window.refresh())?;
    }
    cx.run_until_parked();
    Ok(())
}

fn capture(library: PathBuf, photos: PathBuf, output: &str) -> Result<(), Box<dyn Error>> {
    let text_system = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(text_system, Arc::new(()), || {
        gpui_platform::current_headless_renderer()
    });
    cx.allow_parking();
    cx.update(|cx| init(cx, Brand::NEUTRAL, ColorMode::Light))?;
    cx.update(|cx| set_motion(cx, Motion::Reduced));
    let window = cx
        .open_window(size(px(1200.0), px(760.0)), |window, cx| {
            album::root(library, photos, window, cx)
        })?
        .into();
    for (mode, name) in [(ColorMode::Light, "claro"), (ColorMode::Dark, "escuro")] {
        cx.update(|cx| set_color_mode(cx, mode));
        settle(window, &mut cx)?;
        cx.capture_screenshot(window)?
            .save(format!("{output}-{name}.png"))?;
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    let [library, photos, output] = paths.as_slice() else {
        return Err("use: foto BIBLIOTECA FOTOS SAIDA".into());
    };
    capture(library.into(), photos.into(), output)
}
```

```bash
cargo run -p rookery --example photo -- PASTA_DA_BIBLIOTECA PASTA_DE_FOTOS SAIDA
```

`Motion::Reduced` faz cada mudança aparecer de uma vez, e a foto não pega nada pelo caminho. Chame `set_motion` depois de `init`.

A foto pede a linha principal do programa. Por isso ela é um exemplo com `main`, e não um `#[test]`.
