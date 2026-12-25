Um app inteiro, em um arquivo: guarda uma pasta de fotos, procura, mostra o mosaico, abre a prévia e manda para a lixeira com volta.

```bash
cargo run -p rookery --example album -- PASTA_DA_BIBLIOTECA PASTA_DE_FOTOS
```

A primeira pasta é criada se não existir. A segunda só é lida.

# O que cada parte faz

| Parte | O que mostra |
| :- | :- |
| `PhotoList` | Como os itens da biblioteca viram o `TileSource` que o mosaico pede |
| `add_folder` | Como guardar arquivos, só na primeira vez: guardar o mesmo arquivo de novo cria outro item, e a resposta é `Added::Duplicate`. `Error::LibraryNotFound`, antes de criar, diz que é a primeira vez. Contar os itens não serve, porque a contagem deixa a lixeira de fora. O histórico também não: ele deixa de fora o que uma versão mais nova gravou. Para muitos, use `in_parallel`, do guia `store.md` |
| `PhotoList::selection_of` | Como a escolha da pessoa continua quando a lista é lida de novo |
| `enlarge` | Como abrir o arquivo original e passar a imagem para a tela |
| `Screen::load` | Como ler o banco sem travar a tela |
| `Screen::write` | Como mudar o banco pela tela, uma gravação de cada vez |
| `Screen::offer_undo` | Como o "Desfazer" do aviso traz de volta os itens certos |
| `Screen::content` | O que aparece quando nada foi achado ou algo deu errado |
| `Screen::render` | A moldura, a busca, os botões e o que fica por cima: a prévia e os avisos |
| `open` | Como começar no tema do macOS e trocar junto com ele |
| `window_options` | A barra de título que combina com a `WindowFrame` |
| `set_up_menu` | O menu do app e ⌘Q, que `init` não liga |

# Ler fora da linha que desenha a tela

Disco, banco e imagem nunca rodam na linha que desenha. O caminho é sempre o mesmo:

1. `cx.background_spawn` faz o trabalho demorado em outra linha.
2. `cx.spawn_in` espera a resposta sem travar a tela.
3. `screen.update_in` entrega a resposta à tela, com a janela na mão. Se a janela já fechou, devolve erro, e não há nada a fazer.

A `Task` fica guardada na tela, em `read_task`. Quando a pessoa escreve mais uma letra, a `Task` nova toma o lugar da antiga, e a antiga é cancelada. Uma `Task` que ninguém guarda também é cancelada: guarde, ou chame `detach`.

# Não perder o foco nem a escolha

- **Foco:** um atalho como ⌘F só chega à tela se algo dela estiver em foco. Quando o botão em foco some ou é desativado, o foco vai embora com ele, e os atalhos param sem erro. `cx.on_focus_lost` devolve o foco à tela.
- **Escolha:** `set_source` limpa a seleção, porque as posições mudaram. O exemplo guarda a `Sequence` das escolhidas, acha onde elas estão na lista nova e chama `set_selection`. Sem isso, a pessoa escolhe de novo a cada mudança.

# Gravar

A leitura pode ser cancelada, porque a seguinte traz tudo de novo. A gravação, não: se a `Task` nova tomasse o lugar da antiga, a mudança anterior se perderia. Por isso `write` guarda a anterior e espera por ela antes de começar. Cada gravação abre a `Library`, muda e fecha, para outro app poder gravar também. Quando termina, a tela lê de novo.

Fechar a janela cancela as gravações que ainda estavam na fila. A que já começou termina inteira.

O "Desfazer" de um aviso chama a função contrária com os mesmos itens, como `restore_from_trash`. `Library::undo` não serve ali: ele volta a última operação do app, que pode já ser outra quando a pessoa clica.

# Acompanhar outro programa

Outro app ou a linha de comando podem mudar a biblioteca com a janela aberta. O `Watcher` dorme até alguém gravar, em outra linha, e então a tela lê de novo:

```no_run
use std::path::PathBuf;
use std::time::Duration;

use gpui::{AppContext, Context, Window};
use rookery::store::Reader;

const LIMITE_DA_ESPERA: Duration = Duration::from_secs(60);

struct Tela;

impl Tela {
    fn acompanhar(pasta: PathBuf, janela: &mut Window, cx: &mut Context<Self>) {
        let abrindo = cx.background_spawn(async move { Reader::open(pasta)?.watcher() });
        cx.spawn_in(janela, async move |tela, cx| {
            let mut vigia = abrindo.await;
            while let Ok(mut acordado) = vigia {
                let espera = cx.background_spawn(async move {
                    let mudou = acordado.wait(LIMITE_DA_ESPERA);
                    (mudou, acordado)
                });
                let (mudou, de_volta) = espera.await;
                let na_tela = tela.update_in(cx, |tela, janela, cx| {
                    if matches!(mudou, Ok(true)) {
                        tela.reler(janela, cx);
                    }
                });
                if na_tela.is_err() {
                    return;
                }
                vigia = mudou.map(|_| de_volta);
            }
        })
        .detach();
    }

    fn reler(&mut self, _: &mut Window, _: &mut Context<Self>) {}
}
```

Chame `acompanhar` só quando a biblioteca já existir, como depois da primeira leitura que deu certo. Antes disso, `Reader::open` falha, e o laço termina sem avisar.

Várias mudanças seguidas acordam a tela uma vez só. O que o próprio app grava também acorda. Nos testes de tela, não ligue o `Watcher`: lá tudo roda em uma linha só, e a espera dele trava o teste. Mude a biblioteca por fora e provoque a leitura de outro jeito, como escrever na busca. O guia `testing.md` tem esse teste. O código abaixo não usa o `Watcher`.

# Três conversões

- **Da `ItemEntry` para o `Tile`:** a medida vem em `u16`, e a cor, em `[u8; 3]`. Um item sem imagem tem medida zero, e o mosaico precisa de alguma: o exemplo usa um quadrado cinza.
- **Do item para a legenda:** a `ItemEntry` não traz o nome, para ser pequena. `find_with_names` lê a lista e os nomes juntos, e os dois seguem a mesma ordem. O mosaico pede o nome na linha que desenha, então ele já precisa estar na memória. Não leia uma `ItemDetails` por item: com 100 mil, elas ocupam 70 MB e levam segundos, contra 5 MB dos nomes.
- **Da `Sequence` para o identificador:** as funções que mudam a biblioteca pedem o `ItemId`. O exemplo só pergunta por ele na hora de gravar, na outra linha. Com a biblioteca aberta, a `Sequence` de um item não muda nem passa para outro. Para guardar em um arquivo ou em outro app, use o `ItemId`.
- **Do `Drawing` para a tela:** a GPUI pede os pontos em azul, verde e vermelho, e a imagem vem em vermelho, verde e azul. Sem a troca, as cores saem erradas e nenhum erro aparece. O `Frame` vem do pacote `image`, que precisa estar no `Cargo.toml`: `image = { version = "0.25", default-features = false }`.

# O código

O arquivo é `rookery/examples/album.rs`. Os testes guardam, procuram, mandam para a lixeira e trazem de volta. O guia `testing.md` mostra como.

```no_run
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gpui::{
    AnyElement, App, AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement,
    KeyBinding, Menu, MenuItem, ParentElement, QuitMode, Render, RenderImage, Styled, Task,
    TitlebarOptions, Window, WindowOptions, actions, div, point, px,
};
use image::Frame;
use rookery::store::{Author, Error, ItemEntry, ItemId, Library, Names, Query, Reader, Sequence};
use rookery::tokens::{Brand, Color, ColorMode, neutral};
use rookery::ui::{
    Appearance, Button, Captions, EmptyState, Icon, IconButton, Mosaic, MosaicEvent, NavItem,
    Notice, Notices, Plate, Preview, SearchBox, Searched, Selection, Stage, State, ThemeExt, Tile,
    TileSource, WindowFrame, actions, follow_system, init, set_appearance, set_color_mode,
};
use rookery::{preview, search};

const PREVIEW_SIZE: u32 = 2048;
const WINDOW_BUTTONS: (f32, f32) = (16.0, 15.0);

actions!(album, [Quit]);

struct PhotoList {
    photos: Vec<ItemEntry>,
    names: Names,
    added: usize,
    reader: Mutex<Reader>,
}

impl PhotoList {
    fn search(folder: &Path, typed: &str) -> Result<Self, Error> {
        let reader = Reader::open(folder)?;
        let query = search::parse(typed, &reader.folders()?)?.with_words();
        let (photos, names) = reader.find_with_names(&query)?;
        Ok(Self {
            photos,
            names,
            added: reader.count(&Query::default())?,
            reader: Mutex::new(reader),
        })
    }

    fn sequences(&self, selection: &Selection) -> Vec<Sequence> {
        let selected = selection.indices();
        selected.map(|index| self.photos[index].sequence).collect()
    }

    fn selection_of(&self, sequences: &[Sequence]) -> Selection {
        let sequences: HashSet<&Sequence> = sequences.iter().collect();
        let mut selection = Selection::none();
        for (index, photo) in self.photos.iter().enumerate() {
            if sequences.contains(&photo.sequence) {
                selection.add_range(index..index + 1);
            }
        }
        selection
    }
}

impl TileSource for PhotoList {
    fn total(&self) -> usize {
        self.photos.len()
    }

    fn tile(&self, index: usize) -> Tile {
        let entry = &self.photos[index];
        if entry.width == 0 || entry.height == 0 {
            return Tile {
                width: 1.0,
                height: 1.0,
                color: neutral::N300,
            };
        }
        let [red, green, blue] = entry.color;
        Tile {
            width: f32::from(entry.width),
            height: f32::from(entry.height),
            color: Color::hex(u32::from_be_bytes([0, red, green, blue])),
        }
    }

    fn thumbnail(&self, index: usize) -> Option<Vec<u8>> {
        let sequence = self.photos.get(index)?.sequence;
        self.reader.lock().ok()?.thumbnail(sequence).ok()?
    }

    fn name(&self, index: usize) -> String {
        self.names.name(index).to_owned()
    }

    fn format(&self, index: usize) -> String {
        self.names.format(index).to_owned()
    }
}

fn item_ids(library: &Library, sequences: &[Sequence]) -> Result<Vec<ItemId>, Error> {
    let reader = library.reader()?;
    let items = sequences.iter().map(|sequence| reader.item_id(*sequence));
    items.collect()
}

fn add_folder(folder: &Path, photos: &Path) -> Result<(), Error> {
    let is_new = matches!(Reader::open(folder), Err(Error::LibraryNotFound { .. }));
    let mut library = Library::open_or_create(folder, Author::screen("album"))?;
    if !is_new {
        return Ok(());
    }
    for photo in fs::read_dir(photos).into_iter().flatten().flatten() {
        if photo.path().is_file() {
            library.add(&photo.path())?;
        }
    }
    Ok(())
}

fn enlarge(folder: &Path, sequence: Sequence) -> Option<Arc<RenderImage>> {
    let reader = Reader::open(folder).ok()?;
    let original = reader.original_path(reader.item_id(sequence).ok()?).ok()?;
    let drawing = preview::open(&original, PREVIEW_SIZE).ok()?;
    let mut pixels = drawing.image.into_rgba8();
    for [red, _, blue, _] in pixels.as_chunks_mut::<4>().0 {
        std::mem::swap(red, blue);
    }
    Some(Arc::new(RenderImage::new(vec![Frame::new(pixels)])))
}

struct Screen {
    folder: Arc<Path>,
    typed: String,
    list: Option<Arc<PhotoList>>,
    failure: Option<Error>,
    focus: FocusHandle,
    search_box: Entity<SearchBox>,
    mosaic: Entity<Mosaic>,
    preview: Entity<Preview>,
    notices: Entity<Notices>,
    read_task: Task<()>,
    write_task: Task<()>,
    enlarge_task: Task<()>,
}

impl Screen {
    fn new(folder: PathBuf, photos: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search_box = cx.new(|cx| SearchBox::new("Buscar nas fotos", cx));
        cx.subscribe_in(
            &search_box,
            window,
            |screen, _, procurou: &Searched, window, cx| {
                screen.search(procurou.text.to_string(), window, cx);
            },
        )
        .detach();
        let mosaic = cx.new(|cx| {
            let mut mosaic = Mosaic::new(Arc::new(NoneYet), cx);
            mosaic.show_captions(Captions::Visible, cx);
            mosaic.show_waiting("Abrindo a biblioteca", cx);
            mosaic
        });
        cx.subscribe_in(
            &mosaic,
            window,
            |screen, _, event, window, cx| match event {
                MosaicEvent::Opened(index) | MosaicEvent::PreviewRequested(index) => {
                    screen.open_photo(*index, window, cx);
                }
                MosaicEvent::SelectionChanged => cx.notify(),
                MosaicEvent::MenuRequested(_) => {}
            },
        )
        .detach();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        cx.on_focus_lost(window, |screen, window, cx| screen.focus.focus(window, cx))
            .detach();
        let mut screen = Self {
            folder: folder.into(),
            typed: String::new(),
            list: None,
            failure: None,
            focus,
            search_box,
            mosaic,
            preview: cx.new(Preview::new),
            notices: cx.new(Notices::new),
            read_task: Task::ready(()),
            write_task: Task::ready(()),
            enlarge_task: Task::ready(()),
        };
        screen.add(photos, window, cx);
        screen
    }

    fn add(&mut self, photos: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self.folder.clone();
        self.load(window, cx, move || {
            add_folder(&folder, &photos)?;
            PhotoList::search(&folder, "")
        });
    }

    fn search(&mut self, typed: String, window: &mut Window, cx: &mut Context<Self>) {
        self.typed = typed;
        if self.list.is_some() {
            self.reload(window, cx);
        }
    }

    fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (folder, typed) = (self.folder.clone(), self.typed.clone());
        self.load(window, cx, move || PhotoList::search(&folder, &typed));
    }

    fn write(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&mut Library) -> Result<(), Error> + Send + 'static,
        after: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let previous = std::mem::replace(&mut self.write_task, Task::ready(()));
        let folder = self.folder.clone();
        self.write_task = cx.spawn_in(window, async move |screen, cx| {
            previous.await;
            let writing = cx.background_spawn(async move {
                work(&mut Library::open(&*folder, Author::screen("album"))?)
            });
            let written = writing.await;
            let _window_closed = screen.update_in(cx, |screen, window, cx| {
                match written {
                    Ok(()) => after(screen, window, cx),
                    Err(error) => screen.show_notice(Notice::error(error.to_string()), window, cx),
                }
                screen.reload(window, cx);
            });
        });
    }

    fn show_notice(&mut self, notice: Notice, window: &mut Window, cx: &mut Context<Self>) {
        self.notices
            .update(cx, |notices, cx| notices.show(notice, window, cx));
    }

    fn selected(&self, cx: &App) -> Vec<Sequence> {
        let selection = self.mosaic.read(cx).selection();
        self.list
            .as_ref()
            .map_or_else(Vec::new, |list| list.sequences(selection))
    }

    fn move_to_trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let photos = self.selected(cx);
        let sent = photos.clone();
        self.write(
            window,
            cx,
            move |library| {
                let items = item_ids(library, &sent)?;
                library.move_to_trash(&items)
            },
            move |screen, window, cx| screen.offer_undo(photos, window, cx),
        );
    }

    fn offer_undo(&mut self, photos: Vec<Sequence>, window: &mut Window, cx: &mut Context<Self>) {
        let message = match photos.len() {
            1 => "1 foto na lixeira.".to_owned(),
            many => format!("{many} fotos na lixeira."),
        };
        let screen = cx.weak_entity();
        let notice = Notice::new(message).offer("Desfazer", move |window, cx| {
            let photos = photos.clone();
            let _screen_closed = screen.update(cx, |screen, cx| {
                screen.write(
                    window,
                    cx,
                    move |library| {
                        let items = item_ids(library, &photos)?;
                        library.restore_from_trash(&items)
                    },
                    |_, _, _| {},
                );
            });
        });
        self.show_notice(notice, window, cx);
    }

    fn load(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce() -> Result<PhotoList, Error> + Send + 'static,
    ) {
        let reading = cx.background_spawn(async move { work() });
        self.read_task = cx.spawn_in(window, async move |screen, cx| {
            let loaded = reading.await;
            let _window_closed =
                screen.update_in(cx, |screen, window, cx| screen.show(loaded, window, cx));
        });
    }

    fn show(
        &mut self,
        loaded: Result<PhotoList, Error>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match loaded {
            Ok(list) => {
                let list = Arc::new(list);
                let selected = list.selection_of(&self.selected(cx));
                self.mosaic.update(cx, |mosaic, cx| {
                    mosaic.set_source(list.clone(), window, cx);
                    mosaic.set_selection(selected, cx);
                });
                let is_first = self.list.replace(list).is_none();
                self.failure = None;
                if is_first && !self.typed.is_empty() {
                    self.reload(window, cx);
                }
            }
            Err(error) => self.failure = Some(error),
        }
        cx.notify();
    }

    fn open_photo(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(photo) = self.mosaic.read(cx).photo(index) else {
            return;
        };
        let Some(sequence) = self.list.as_ref().map(|list| list.photos[index].sequence) else {
            return;
        };
        self.preview
            .update(cx, |preview, cx| preview.open(photo, window, cx));
        let folder = self.folder.clone();
        let enlarging = cx.background_spawn(async move { enlarge(&folder, sequence) });
        self.enlarge_task = cx.spawn(async move |screen, cx| {
            if let Some(large) = enlarging.await {
                let _window_closed = screen.update(cx, |screen, cx| {
                    screen
                        .preview
                        .update(cx, |preview, cx| preview.set_image(large, cx));
                });
            }
        });
    }

    fn content(&self) -> AnyElement {
        if let Some(error) = &self.failure {
            return EmptyState::new(Icon::Alert, error.what_happened(), error.next_step())
                .into_any_element();
        }
        match &self.list {
            Some(list) if list.photos.is_empty() => {
                EmptyState::new(Icon::Search, "Nenhuma foto", "Escreva outra palavra.")
                    .into_any_element()
            }
            _ => self.mosaic.clone().into_any_element(),
        }
    }
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let added = self.list.as_ref().map_or(0, |list| list.added);
        let (label, other_mode) = match cx.theme().mode {
            ColorMode::Light => ("Tema escuro", ColorMode::Dark),
            ColorMode::Dark => ("Tema claro", ColorMode::Light),
        };
        let trash_button = IconButton::new("lixeira", Icon::Trash, "Mandar para a lixeira");
        let trash_button = if self.mosaic.read(cx).selection().is_empty() {
            trash_button.disabled("Escolha uma foto antes.")
        } else {
            trash_button
                .on_click(cx.listener(|screen, _, window, cx| screen.move_to_trash(window, cx)))
        };
        let window_frame = WindowFrame::new(Plate::new("album"), self.content())
            .in_sidebar(
                NavItem::new("tudo", Icon::Library, "Tudo")
                    .count(added.to_string())
                    .state(State::Active),
            )
            .tool(self.search_box.clone())
            .tool(trash_button)
            .tool(
                Button::new("tema", label).on_click(move |_, _, cx| set_color_mode(cx, other_mode)),
            );
        div()
            .relative()
            .size_full()
            .track_focus(&self.focus)
            .on_action(cx.listener(|screen, _: &actions::Find, window, cx| {
                screen
                    .search_box
                    .update(cx, |search_box, cx| search_box.focus(window, cx));
            }))
            .child(window_frame)
            .child(self.preview.clone())
            .child(self.notices.clone())
    }
}

struct NoneYet;

impl TileSource for NoneYet {
    fn total(&self) -> usize {
        0
    }

    fn tile(&self, _: usize) -> Tile {
        Tile {
            width: 1.0,
            height: 1.0,
            color: neutral::N300,
        }
    }

    fn thumbnail(&self, _: usize) -> Option<Vec<u8>> {
        None
    }
}

pub fn root(library: PathBuf, photos: PathBuf, window: &mut Window, cx: &mut App) -> Entity<Stage> {
    let screen = cx.new(|cx| Screen::new(library, photos, window, cx));
    cx.new(|cx| Stage::new(screen, window, cx))
}

fn window_options() -> WindowOptions {
    let (left, top) = WINDOW_BUTTONS;
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("album".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(left), px(top))),
        }),
        ..WindowOptions::default()
    }
}

fn set_up_menu(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
    cx.set_menus([Menu::new("album").items([MenuItem::action("Encerrar o album", Quit)])]);
}

pub fn open(library: PathBuf, photos: PathBuf, cx: &mut App) {
    init(cx, Brand::NEUTRAL, ColorMode::Light).expect("as fontes vêm no pacote");
    set_appearance(cx, Appearance::System);
    set_up_menu(cx);
    let opening = cx.open_window(window_options(), |window, cx| {
        follow_system(window, cx);
        root(library, photos, window, cx)
    });
    cx.spawn(async move |cx| {
        let opened = opening.await;
        cx.update(|cx| match opened {
            Ok(_) => cx.activate(true),
            Err(error) => {
                eprintln!("{error}");
                cx.quit();
            }
        });
    })
    .detach();
}

fn main() {
    let mut paths = std::env::args_os().skip(1).map(PathBuf::from);
    let (Some(library), Some(photos)) = (paths.next(), paths.next()) else {
        return eprintln!("use: album BIBLIOTECA FOTOS");
    };
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| open(library, photos, cx));
}
```
