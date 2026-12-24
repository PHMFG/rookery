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

const LADO_DA_PREVIA: u32 = 2048;
const BOTOES_DA_JANELA: (f32, f32) = (16.0, 15.0);

actions!(album, [Sair]);

struct Lista {
    fotos: Vec<ItemEntry>,
    nomes: Names,
    guardadas: usize,
    leitor: Mutex<Reader>,
}

impl Lista {
    fn procurar(pasta: &Path, escrito: &str) -> Result<Self, Error> {
        let leitor = Reader::open(pasta)?;
        let consulta = search::parse(escrito, &leitor.folders()?)?.with_words();
        let (fotos, nomes) = leitor.find_with_names(&consulta)?;
        Ok(Self {
            fotos,
            nomes,
            guardadas: leitor.count(&Query::default())?,
            leitor: Mutex::new(leitor),
        })
    }

    fn ordens(&self, selecao: &Selection) -> Vec<Sequence> {
        let escolhidos = selecao.indices();
        escolhidos.map(|onde| self.fotos[onde].sequence).collect()
    }

    fn onde_estao(&self, ordens: &[Sequence]) -> Selection {
        let ordens: HashSet<&Sequence> = ordens.iter().collect();
        let mut selecao = Selection::none();
        for (onde, foto) in self.fotos.iter().enumerate() {
            if ordens.contains(&foto.sequence) {
                selecao.add_range(onde..onde + 1);
            }
        }
        selecao
    }
}

impl TileSource for Lista {
    fn total(&self) -> usize {
        self.fotos.len()
    }

    fn tile(&self, indice: usize) -> Tile {
        let entrada = &self.fotos[indice];
        if entrada.width == 0 || entrada.height == 0 {
            return Tile {
                width: 1.0,
                height: 1.0,
                color: neutral::N300,
            };
        }
        let [vermelho, verde, azul] = entrada.color;
        Tile {
            width: f32::from(entrada.width),
            height: f32::from(entrada.height),
            color: Color::hex(u32::from_be_bytes([0, vermelho, verde, azul])),
        }
    }

    fn thumbnail(&self, indice: usize) -> Option<Vec<u8>> {
        let ordem = self.fotos.get(indice)?.sequence;
        self.leitor.lock().ok()?.thumbnail(ordem).ok()?
    }

    fn name(&self, indice: usize) -> String {
        self.nomes.name(indice).to_owned()
    }

    fn format(&self, indice: usize) -> String {
        self.nomes.format(indice).to_owned()
    }
}

fn identificar(biblioteca: &Library, ordens: &[Sequence]) -> Result<Vec<ItemId>, Error> {
    let leitor = biblioteca.reader()?;
    let itens = ordens.iter().map(|ordem| leitor.item_id(*ordem));
    itens.collect()
}

fn guardar_pasta(pasta: &Path, fotos: &Path) -> Result<(), Error> {
    let e_nova = matches!(Reader::open(pasta), Err(Error::LibraryNotFound { .. }));
    let mut biblioteca = Library::open_or_create(pasta, Author::screen("album"))?;
    if !e_nova {
        return Ok(());
    }
    for foto in fs::read_dir(fotos).into_iter().flatten().flatten() {
        if foto.path().is_file() {
            biblioteca.add(&foto.path())?;
        }
    }
    Ok(())
}

fn ampliar(pasta: &Path, ordem: Sequence) -> Option<Arc<RenderImage>> {
    let leitor = Reader::open(pasta).ok()?;
    let original = leitor.original_path(leitor.item_id(ordem).ok()?).ok()?;
    let desenho = preview::open(&original, LADO_DA_PREVIA).ok()?;
    let mut pixels = desenho.image.into_rgba8();
    for [vermelho, _, azul, _] in pixels.as_chunks_mut::<4>().0 {
        std::mem::swap(vermelho, azul);
    }
    Some(Arc::new(RenderImage::new(vec![Frame::new(pixels)])))
}

struct Tela {
    pasta: Arc<Path>,
    escrito: String,
    lista: Option<Arc<Lista>>,
    falha: Option<Error>,
    foco: FocusHandle,
    busca: Entity<SearchBox>,
    mosaico: Entity<Mosaic>,
    previa: Entity<Preview>,
    avisos: Entity<Notices>,
    leitura: Task<()>,
    gravacao: Task<()>,
    ampliacao: Task<()>,
}

impl Tela {
    fn nova(pasta: PathBuf, fotos: PathBuf, janela: &mut Window, cx: &mut Context<Self>) -> Self {
        let busca = cx.new(|cx| SearchBox::new("Buscar nas fotos", cx));
        cx.subscribe_in(
            &busca,
            janela,
            |tela, _, procurou: &Searched, janela, cx| {
                tela.procurar(procurou.text.to_string(), janela, cx);
            },
        )
        .detach();
        let mosaico = cx.new(|cx| {
            let mut mosaico = Mosaic::new(Arc::new(Nenhuma), cx);
            mosaico.show_captions(Captions::Visible, cx);
            mosaico.show_waiting("Abrindo a biblioteca", cx);
            mosaico
        });
        cx.subscribe_in(
            &mosaico,
            janela,
            |tela, _, evento, janela, cx| match evento {
                MosaicEvent::Opened(indice) | MosaicEvent::PreviewRequested(indice) => {
                    tela.abrir_foto(*indice, janela, cx);
                }
                MosaicEvent::SelectionChanged => cx.notify(),
                MosaicEvent::MenuRequested(_) => {}
            },
        )
        .detach();
        let foco = cx.focus_handle();
        foco.focus(janela, cx);
        cx.on_focus_lost(janela, |tela, janela, cx| tela.foco.focus(janela, cx))
            .detach();
        let mut tela = Self {
            pasta: pasta.into(),
            escrito: String::new(),
            lista: None,
            falha: None,
            foco,
            busca,
            mosaico,
            previa: cx.new(Preview::new),
            avisos: cx.new(Notices::new),
            leitura: Task::ready(()),
            gravacao: Task::ready(()),
            ampliacao: Task::ready(()),
        };
        tela.guardar(fotos, janela, cx);
        tela
    }

    fn guardar(&mut self, fotos: PathBuf, janela: &mut Window, cx: &mut Context<Self>) {
        let pasta = self.pasta.clone();
        self.ler(janela, cx, move || {
            guardar_pasta(&pasta, &fotos)?;
            Lista::procurar(&pasta, "")
        });
    }

    fn procurar(&mut self, escrito: String, janela: &mut Window, cx: &mut Context<Self>) {
        self.escrito = escrito;
        if self.lista.is_some() {
            self.reler(janela, cx);
        }
    }

    fn reler(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let (pasta, escrito) = (self.pasta.clone(), self.escrito.clone());
        self.ler(janela, cx, move || Lista::procurar(&pasta, &escrito));
    }

    fn gravar(
        &mut self,
        janela: &mut Window,
        cx: &mut Context<Self>,
        trabalho: impl FnOnce(&mut Library) -> Result<(), Error> + Send + 'static,
        depois: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let anterior = std::mem::replace(&mut self.gravacao, Task::ready(()));
        let pasta = self.pasta.clone();
        self.gravacao = cx.spawn_in(janela, async move |tela, cx| {
            anterior.await;
            let gravando = cx.background_spawn(async move {
                trabalho(&mut Library::open(&*pasta, Author::screen("album"))?)
            });
            let gravou = gravando.await;
            let _a_janela_fechou = tela.update_in(cx, |tela, janela, cx| {
                match gravou {
                    Ok(()) => depois(tela, janela, cx),
                    Err(erro) => tela.avisar(Notice::error(erro.to_string()), janela, cx),
                }
                tela.reler(janela, cx);
            });
        });
    }

    fn avisar(&mut self, aviso: Notice, janela: &mut Window, cx: &mut Context<Self>) {
        self.avisos
            .update(cx, |avisos, cx| avisos.show(aviso, janela, cx));
    }

    fn escolhidas(&self, cx: &App) -> Vec<Sequence> {
        let selecao = self.mosaico.read(cx).selection();
        self.lista
            .as_ref()
            .map_or_else(Vec::new, |lista| lista.ordens(selecao))
    }

    fn mandar_para_lixeira(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let fotos = self.escolhidas(cx);
        let mandadas = fotos.clone();
        self.gravar(
            janela,
            cx,
            move |biblioteca| {
                let itens = identificar(biblioteca, &mandadas)?;
                biblioteca.move_to_trash(&itens)
            },
            move |tela, janela, cx| tela.oferecer_volta(fotos, janela, cx),
        );
    }

    fn oferecer_volta(
        &mut self,
        fotos: Vec<Sequence>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let frase = match fotos.len() {
            1 => "1 foto na lixeira.".to_owned(),
            muitas => format!("{muitas} fotos na lixeira."),
        };
        let tela = cx.weak_entity();
        let aviso = Notice::new(frase).offer("Desfazer", move |janela, cx| {
            let fotos = fotos.clone();
            let _a_tela_fechou = tela.update(cx, |tela, cx| {
                tela.gravar(
                    janela,
                    cx,
                    move |biblioteca| {
                        let itens = identificar(biblioteca, &fotos)?;
                        biblioteca.restore_from_trash(&itens)
                    },
                    |_, _, _| {},
                );
            });
        });
        self.avisar(aviso, janela, cx);
    }

    fn ler(
        &mut self,
        janela: &mut Window,
        cx: &mut Context<Self>,
        trabalho: impl FnOnce() -> Result<Lista, Error> + Send + 'static,
    ) {
        let lendo = cx.background_spawn(async move { trabalho() });
        self.leitura = cx.spawn_in(janela, async move |tela, cx| {
            let lida = lendo.await;
            let _a_janela_fechou =
                tela.update_in(cx, |tela, janela, cx| tela.mostrar(lida, janela, cx));
        });
    }

    fn mostrar(&mut self, lida: Result<Lista, Error>, janela: &mut Window, cx: &mut Context<Self>) {
        match lida {
            Ok(lista) => {
                let lista = Arc::new(lista);
                let escolhidas = lista.onde_estao(&self.escolhidas(cx));
                self.mosaico.update(cx, |mosaico, cx| {
                    mosaico.set_source(lista.clone(), janela, cx);
                    mosaico.set_selection(escolhidas, cx);
                });
                let primeira = self.lista.replace(lista).is_none();
                self.falha = None;
                if primeira && !self.escrito.is_empty() {
                    self.reler(janela, cx);
                }
            }
            Err(erro) => self.falha = Some(erro),
        }
        cx.notify();
    }

    fn abrir_foto(&mut self, indice: usize, janela: &mut Window, cx: &mut Context<Self>) {
        let Some(foto) = self.mosaico.read(cx).photo(indice) else {
            return;
        };
        let Some(ordem) = self
            .lista
            .as_ref()
            .map(|lista| lista.fotos[indice].sequence)
        else {
            return;
        };
        self.previa
            .update(cx, |previa, cx| previa.open(foto, janela, cx));
        let pasta = self.pasta.clone();
        let ampliando = cx.background_spawn(async move { ampliar(&pasta, ordem) });
        self.ampliacao = cx.spawn(async move |tela, cx| {
            if let Some(grande) = ampliando.await {
                let _a_janela_fechou = tela.update(cx, |tela, cx| {
                    tela.previa
                        .update(cx, |previa, cx| previa.set_image(grande, cx));
                });
            }
        });
    }

    fn conteudo(&self) -> AnyElement {
        if let Some(erro) = &self.falha {
            return EmptyState::new(Icon::Alert, erro.what_happened(), erro.next_step())
                .into_any_element();
        }
        match &self.lista {
            Some(lista) if lista.fotos.is_empty() => {
                EmptyState::new(Icon::Search, "Nenhuma foto", "Escreva outra palavra.")
                    .into_any_element()
            }
            _ => self.mosaico.clone().into_any_element(),
        }
    }
}

impl Render for Tela {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let guardadas = self.lista.as_ref().map_or(0, |lista| lista.guardadas);
        let (rotulo, outro) = match cx.theme().mode {
            ColorMode::Light => ("Tema escuro", ColorMode::Dark),
            ColorMode::Dark => ("Tema claro", ColorMode::Light),
        };
        let lixeira = IconButton::new("lixeira", Icon::Trash, "Mandar para a lixeira");
        let lixeira = if self.mosaico.read(cx).selection().is_empty() {
            lixeira.disabled("Escolha uma foto antes.")
        } else {
            lixeira
                .on_click(cx.listener(|tela, _, janela, cx| tela.mandar_para_lixeira(janela, cx)))
        };
        let moldura = WindowFrame::new(Plate::new("album"), self.conteudo())
            .in_sidebar(
                NavItem::new("tudo", Icon::Library, "Tudo")
                    .count(guardadas.to_string())
                    .state(State::Active),
            )
            .tool(self.busca.clone())
            .tool(lixeira)
            .tool(Button::new("tema", rotulo).on_click(move |_, _, cx| set_color_mode(cx, outro)));
        div()
            .relative()
            .size_full()
            .track_focus(&self.foco)
            .on_action(cx.listener(|tela, _: &actions::Find, janela, cx| {
                tela.busca.update(cx, |busca, cx| busca.focus(janela, cx));
            }))
            .child(moldura)
            .child(self.previa.clone())
            .child(self.avisos.clone())
    }
}

struct Nenhuma;

impl TileSource for Nenhuma {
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

pub fn raiz(
    biblioteca: PathBuf,
    fotos: PathBuf,
    janela: &mut Window,
    cx: &mut App,
) -> Entity<Stage> {
    let tela = cx.new(|cx| Tela::nova(biblioteca, fotos, janela, cx));
    cx.new(|cx| Stage::new(tela, janela, cx))
}

fn opcoes_da_janela() -> WindowOptions {
    let (esquerda, topo) = BOTOES_DA_JANELA;
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("album".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(esquerda), px(topo))),
        }),
        ..WindowOptions::default()
    }
}

fn ligar_o_menu(cx: &mut App) {
    cx.on_action(|_: &Sair, cx| cx.quit());
    cx.bind_keys([KeyBinding::new("cmd-q", Sair, None)]);
    cx.set_menus([Menu::new("album").items([MenuItem::action("Encerrar o album", Sair)])]);
}

pub fn abrir(biblioteca: PathBuf, fotos: PathBuf, cx: &mut App) {
    init(cx, Brand::NEUTRAL, ColorMode::Light).expect("as fontes vêm no pacote");
    set_appearance(cx, Appearance::System);
    ligar_o_menu(cx);
    let abertura = cx.open_window(opcoes_da_janela(), |janela, cx| {
        follow_system(janela, cx);
        raiz(biblioteca, fotos, janela, cx)
    });
    cx.spawn(async move |cx| {
        let aberta = abertura.await;
        cx.update(|cx| match aberta {
            Ok(_) => cx.activate(true),
            Err(erro) => {
                eprintln!("{erro}");
                cx.quit();
            }
        });
    })
    .detach();
}

fn main() {
    let mut caminhos = std::env::args_os().skip(1).map(PathBuf::from);
    let (Some(biblioteca), Some(fotos)) = (caminhos.next(), caminhos.next()) else {
        return eprintln!("use: album BIBLIOTECA FOTOS");
    };
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| abrir(biblioteca, fotos, cx));
}
