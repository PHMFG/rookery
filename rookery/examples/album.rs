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
use rookery::store::{Autor, Biblioteca, Consulta, Entrada, Erro, ItemId, Leitor, Nomes, Ordem};
use rookery::tokens::{Brand, Color, ColorMode, neutral};
use rookery::ui::{
    Acervo, Aspecto, Aviso, Avisos, Botao, BotaoDeIcone, Busca, ComTema, Estado, EventoDoMosaico,
    Icone, ItemDeNavegacao, Legenda, Moldura, Mosaico, Palco, Placa, Previa, Procurou, Quadro,
    Selecao, Vazio, acoes, acompanhar_sistema, iniciar, trocar_aspecto, trocar_modo,
};
use rookery::{preview, search};

const LADO_DA_PREVIA: u32 = 2048;
const BOTOES_DA_JANELA: (f32, f32) = (16.0, 15.0);

actions!(album, [Sair]);

struct Lista {
    fotos: Vec<Entrada>,
    nomes: Nomes,
    guardadas: usize,
    leitor: Mutex<Leitor>,
}

impl Lista {
    fn procurar(pasta: &Path, escrito: &str) -> Result<Self, Erro> {
        let leitor = Leitor::abrir(pasta)?;
        let consulta = search::ler(escrito, &leitor.pastas()?)?.com_palavras();
        let (fotos, nomes) = leitor.procurar_com_nomes(&consulta)?;
        Ok(Self {
            fotos,
            nomes,
            guardadas: leitor.contar(&Consulta::default())?,
            leitor: Mutex::new(leitor),
        })
    }

    fn ordens(&self, selecao: &Selecao) -> Vec<Ordem> {
        let escolhidos = selecao.indices();
        escolhidos.map(|onde| self.fotos[onde].ordem).collect()
    }

    fn onde_estao(&self, ordens: &[Ordem]) -> Selecao {
        let ordens: HashSet<&Ordem> = ordens.iter().collect();
        let mut selecao = Selecao::nenhuma();
        for (onde, foto) in self.fotos.iter().enumerate() {
            if ordens.contains(&foto.ordem) {
                selecao.juntar(onde..onde + 1);
            }
        }
        selecao
    }
}

impl Acervo for Lista {
    fn total(&self) -> usize {
        self.fotos.len()
    }

    fn quadro(&self, indice: usize) -> Quadro {
        let entrada = &self.fotos[indice];
        if entrada.largura == 0 || entrada.altura == 0 {
            return Quadro {
                largura: 1.0,
                altura: 1.0,
                cor: neutral::N300,
            };
        }
        let [vermelho, verde, azul] = entrada.cor;
        Quadro {
            largura: f32::from(entrada.largura),
            altura: f32::from(entrada.altura),
            cor: Color::hex(u32::from_be_bytes([0, vermelho, verde, azul])),
        }
    }

    fn miniatura(&self, indice: usize) -> Option<Vec<u8>> {
        let ordem = self.fotos.get(indice)?.ordem;
        self.leitor.lock().ok()?.miniatura(ordem).ok()?
    }

    fn nome(&self, indice: usize) -> String {
        self.nomes.nome(indice).to_owned()
    }

    fn formato(&self, indice: usize) -> String {
        self.nomes.formato(indice).to_owned()
    }
}

fn identificar(biblioteca: &Biblioteca, ordens: &[Ordem]) -> Result<Vec<ItemId>, Erro> {
    let leitor = biblioteca.leitor()?;
    let itens = ordens.iter().map(|ordem| leitor.identificador(*ordem));
    itens.collect()
}

fn guardar_pasta(pasta: &Path, fotos: &Path) -> Result<(), Erro> {
    let e_nova = matches!(
        Leitor::abrir(pasta),
        Err(Erro::BibliotecaNaoEncontrada { .. })
    );
    let mut biblioteca = Biblioteca::abrir_ou_criar(pasta, Autor::tela("album"))?;
    if !e_nova {
        return Ok(());
    }
    for foto in fs::read_dir(fotos).into_iter().flatten().flatten() {
        if foto.path().is_file() {
            biblioteca.guardar(&foto.path())?;
        }
    }
    Ok(())
}

fn ampliar(pasta: &Path, ordem: Ordem) -> Option<Arc<RenderImage>> {
    let leitor = Leitor::abrir(pasta).ok()?;
    let original = leitor.original(leitor.identificador(ordem).ok()?).ok()?;
    let desenho = preview::abrir(&original, LADO_DA_PREVIA).ok()?;
    let mut pixels = desenho.imagem.into_rgba8();
    for [vermelho, _, azul, _] in pixels.as_chunks_mut::<4>().0 {
        std::mem::swap(vermelho, azul);
    }
    Some(Arc::new(RenderImage::new(vec![Frame::new(pixels)])))
}

struct Tela {
    pasta: Arc<Path>,
    escrito: String,
    lista: Option<Arc<Lista>>,
    falha: Option<Erro>,
    foco: FocusHandle,
    busca: Entity<Busca>,
    mosaico: Entity<Mosaico>,
    previa: Entity<Previa>,
    avisos: Entity<Avisos>,
    leitura: Task<()>,
    gravacao: Task<()>,
    ampliacao: Task<()>,
}

impl Tela {
    fn nova(pasta: PathBuf, fotos: PathBuf, janela: &mut Window, cx: &mut Context<Self>) -> Self {
        let busca = cx.new(|cx| Busca::nova("Buscar nas fotos", cx));
        cx.subscribe_in(
            &busca,
            janela,
            |tela, _, procurou: &Procurou, janela, cx| {
                tela.procurar(procurou.texto.to_string(), janela, cx);
            },
        )
        .detach();
        let mosaico = cx.new(|cx| {
            let mut mosaico = Mosaico::novo(Arc::new(Nenhuma), cx);
            mosaico.mostrar_legendas(Legenda::Visivel, cx);
            mosaico.esperar("Abrindo a biblioteca", cx);
            mosaico
        });
        cx.subscribe_in(
            &mosaico,
            janela,
            |tela, _, evento, janela, cx| match evento {
                EventoDoMosaico::Abriu(indice) | EventoDoMosaico::PediuPrevia(indice) => {
                    tela.abrir_foto(*indice, janela, cx);
                }
                EventoDoMosaico::MudouSelecao => cx.notify(),
                EventoDoMosaico::PediuMenu(_) => {}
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
            previa: cx.new(Previa::nova),
            avisos: cx.new(Avisos::novos),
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
        trabalho: impl FnOnce(&mut Biblioteca) -> Result<(), Erro> + Send + 'static,
        depois: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let anterior = std::mem::replace(&mut self.gravacao, Task::ready(()));
        let pasta = self.pasta.clone();
        self.gravacao = cx.spawn_in(janela, async move |tela, cx| {
            anterior.await;
            let gravando = cx.background_spawn(async move {
                trabalho(&mut Biblioteca::abrir(&*pasta, Autor::tela("album"))?)
            });
            let gravou = gravando.await;
            let _a_janela_fechou = tela.update_in(cx, |tela, janela, cx| {
                match gravou {
                    Ok(()) => depois(tela, janela, cx),
                    Err(erro) => tela.avisar(Aviso::erro(erro.to_string()), janela, cx),
                }
                tela.reler(janela, cx);
            });
        });
    }

    fn avisar(&mut self, aviso: Aviso, janela: &mut Window, cx: &mut Context<Self>) {
        self.avisos
            .update(cx, |avisos, cx| avisos.mostrar(aviso, janela, cx));
    }

    fn escolhidas(&self, cx: &App) -> Vec<Ordem> {
        let selecao = self.mosaico.read(cx).selecao();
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
                biblioteca.mandar_para_lixeira(&itens)
            },
            move |tela, janela, cx| tela.oferecer_volta(fotos, janela, cx),
        );
    }

    fn oferecer_volta(&mut self, fotos: Vec<Ordem>, janela: &mut Window, cx: &mut Context<Self>) {
        let frase = match fotos.len() {
            1 => "1 foto na lixeira.".to_owned(),
            muitas => format!("{muitas} fotos na lixeira."),
        };
        let tela = cx.weak_entity();
        let aviso = Aviso::novo(frase).oferecer("Desfazer", move |janela, cx| {
            let fotos = fotos.clone();
            let _a_tela_fechou = tela.update(cx, |tela, cx| {
                tela.gravar(
                    janela,
                    cx,
                    move |biblioteca| {
                        let itens = identificar(biblioteca, &fotos)?;
                        biblioteca.trazer_da_lixeira(&itens)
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
        trabalho: impl FnOnce() -> Result<Lista, Erro> + Send + 'static,
    ) {
        let lendo = cx.background_spawn(async move { trabalho() });
        self.leitura = cx.spawn_in(janela, async move |tela, cx| {
            let lida = lendo.await;
            let _a_janela_fechou =
                tela.update_in(cx, |tela, janela, cx| tela.mostrar(lida, janela, cx));
        });
    }

    fn mostrar(&mut self, lida: Result<Lista, Erro>, janela: &mut Window, cx: &mut Context<Self>) {
        match lida {
            Ok(lista) => {
                let lista = Arc::new(lista);
                let escolhidas = lista.onde_estao(&self.escolhidas(cx));
                self.mosaico.update(cx, |mosaico, cx| {
                    mosaico.trocar_acervo(lista.clone(), janela, cx);
                    mosaico.trocar_selecao(escolhidas, cx);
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
        let Some(foto) = self.mosaico.read(cx).foto(indice) else {
            return;
        };
        let Some(ordem) = self.lista.as_ref().map(|lista| lista.fotos[indice].ordem) else {
            return;
        };
        self.previa
            .update(cx, |previa, cx| previa.abrir(foto, janela, cx));
        let pasta = self.pasta.clone();
        let ampliando = cx.background_spawn(async move { ampliar(&pasta, ordem) });
        self.ampliacao = cx.spawn(async move |tela, cx| {
            if let Some(grande) = ampliando.await {
                let _a_janela_fechou = tela.update(cx, |tela, cx| {
                    tela.previa
                        .update(cx, |previa, cx| previa.trocar_imagem(grande, cx));
                });
            }
        });
    }

    fn conteudo(&self) -> AnyElement {
        if let Some(erro) = &self.falha {
            return Vazio::novo(Icone::Aviso, erro.o_que_houve(), erro.proximo_passo())
                .into_any_element();
        }
        match &self.lista {
            Some(lista) if lista.fotos.is_empty() => {
                Vazio::novo(Icone::Buscar, "Nenhuma foto", "Escreva outra palavra.")
                    .into_any_element()
            }
            _ => self.mosaico.clone().into_any_element(),
        }
    }
}

impl Render for Tela {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let guardadas = self.lista.as_ref().map_or(0, |lista| lista.guardadas);
        let (rotulo, outro) = match cx.tema().mode {
            ColorMode::Light => ("Tema escuro", ColorMode::Dark),
            ColorMode::Dark => ("Tema claro", ColorMode::Light),
        };
        let lixeira = BotaoDeIcone::novo("lixeira", Icone::Lixeira, "Mandar para a lixeira");
        let lixeira = if self.mosaico.read(cx).selecao().vazia() {
            lixeira.desativado("Escolha uma foto antes.")
        } else {
            lixeira
                .ao_clicar(cx.listener(|tela, _, janela, cx| tela.mandar_para_lixeira(janela, cx)))
        };
        let moldura = Moldura::nova(Placa::nova("album"), self.conteudo())
            .na_barra(
                ItemDeNavegacao::novo("tudo", Icone::Biblioteca, "Tudo")
                    .contagem(guardadas.to_string())
                    .estado(Estado::Ativo),
            )
            .ferramenta(self.busca.clone())
            .ferramenta(lixeira)
            .ferramenta(
                Botao::novo("tema", rotulo).ao_clicar(move |_, _, cx| trocar_modo(cx, outro)),
            );
        div()
            .relative()
            .size_full()
            .track_focus(&self.foco)
            .on_action(cx.listener(|tela, _: &acoes::Procurar, janela, cx| {
                tela.busca.update(cx, |busca, cx| busca.chamar(janela, cx));
            }))
            .child(moldura)
            .child(self.previa.clone())
            .child(self.avisos.clone())
    }
}

struct Nenhuma;

impl Acervo for Nenhuma {
    fn total(&self) -> usize {
        0
    }

    fn quadro(&self, _: usize) -> Quadro {
        Quadro {
            largura: 1.0,
            altura: 1.0,
            cor: neutral::N300,
        }
    }

    fn miniatura(&self, _: usize) -> Option<Vec<u8>> {
        None
    }
}

pub fn raiz(
    biblioteca: PathBuf,
    fotos: PathBuf,
    janela: &mut Window,
    cx: &mut App,
) -> Entity<Palco> {
    let tela = cx.new(|cx| Tela::nova(biblioteca, fotos, janela, cx));
    cx.new(|cx| Palco::novo(tela, janela, cx))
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
    iniciar(cx, Brand::NEUTRAL, ColorMode::Light).expect("as fontes vêm no pacote");
    trocar_aspecto(cx, Aspecto::DoSistema);
    ligar_o_menu(cx);
    let abertura = cx.open_window(opcoes_da_janela(), |janela, cx| {
        acompanhar_sistema(janela, cx);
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
