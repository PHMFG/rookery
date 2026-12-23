use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gpui::{
    AnyElement, App, AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, QuitMode, Render, RenderImage, Styled, Task, Window, WindowOptions, div,
};
use image::Frame;
use rookery::store::{Autor, Biblioteca, Consulta, Entrada, Erro, Ficha, Leitor, Ordem};
use rookery::tokens::{Cor, Marca, Modo, neutro};
use rookery::ui::{
    Acervo, Botao, Busca, ComTema, Estado, EventoDoMosaico, Icone, ItemDeNavegacao, Legenda,
    Moldura, Mosaico, Palco, Placa, Previa, Procurou, Quadro, Vazio, acoes, iniciar, trocar_modo,
};
use rookery::{preview, search};

const LADO_DA_PREVIA: u32 = 2048;

struct Foto {
    entrada: Entrada,
    ficha: Ficha,
}

struct Lista {
    fotos: Vec<Foto>,
    guardadas: usize,
    leitor: Mutex<Leitor>,
}

impl Lista {
    fn procurar(pasta: &Path, escrito: &str) -> Result<Self, Erro> {
        let leitor = Leitor::abrir(pasta)?;
        let consulta = search::ler(escrito, &leitor.pastas()?)?.com_palavras();
        let fotos = leitor
            .procurar(&consulta)?
            .into_iter()
            .map(|entrada| {
                let ficha = leitor.ficha(leitor.identificador(entrada.ordem)?)?;
                Ok(Foto { entrada, ficha })
            })
            .collect::<Result<_, Erro>>()?;
        Ok(Self {
            fotos,
            guardadas: leitor.contar(&Consulta::default())?,
            leitor: Mutex::new(leitor),
        })
    }
}

impl Acervo for Lista {
    fn total(&self) -> usize {
        self.fotos.len()
    }

    fn quadro(&self, indice: usize) -> Quadro {
        let entrada = &self.fotos[indice].entrada;
        if entrada.largura == 0 || entrada.altura == 0 {
            return Quadro {
                largura: 1.0,
                altura: 1.0,
                cor: neutro::N300,
            };
        }
        let [vermelho, verde, azul] = entrada.cor;
        Quadro {
            largura: f32::from(entrada.largura),
            altura: f32::from(entrada.altura),
            cor: Cor::hex(u32::from_be_bytes([0, vermelho, verde, azul])),
        }
    }

    fn miniatura(&self, indice: usize) -> Option<Vec<u8>> {
        let ordem = self.fotos.get(indice)?.entrada.ordem;
        self.leitor.lock().ok()?.miniatura(ordem).ok()?
    }

    fn nome(&self, indice: usize) -> String {
        self.fotos[indice].ficha.nome.clone()
    }

    fn formato(&self, indice: usize) -> String {
        self.fotos[indice].ficha.formato.clone()
    }
}

fn guardar_pasta(pasta: &Path, fotos: &Path) -> Result<(), Erro> {
    let mut biblioteca = Biblioteca::abrir_ou_criar(pasta, Autor::tela("album"))?;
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
    lista: Option<Arc<Lista>>,
    falha: Option<Erro>,
    foco: FocusHandle,
    busca: Entity<Busca>,
    mosaico: Entity<Mosaico>,
    previa: Entity<Previa>,
    leitura: Task<()>,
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
        cx.subscribe_in(&mosaico, janela, |tela, _, evento, janela, cx| {
            if let EventoDoMosaico::Abriu(indice) | EventoDoMosaico::PediuPrevia(indice) = evento {
                tela.abrir_foto(*indice, janela, cx);
            }
        })
        .detach();
        let foco = cx.focus_handle();
        foco.focus(janela, cx);
        let mut tela = Self {
            pasta: pasta.into(),
            lista: None,
            falha: None,
            foco,
            busca,
            mosaico,
            previa: cx.new(Previa::nova),
            leitura: Task::ready(()),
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
        if self.lista.is_some() {
            let pasta = self.pasta.clone();
            self.ler(janela, cx, move || Lista::procurar(&pasta, &escrito));
        }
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
                self.mosaico.update(cx, |mosaico, cx| {
                    mosaico.trocar_acervo(lista.clone(), janela, cx);
                });
                self.lista = Some(lista);
                self.falha = None;
            }
            Err(erro) => self.falha = Some(erro),
        }
        cx.notify();
    }

    fn abrir_foto(&mut self, indice: usize, janela: &mut Window, cx: &mut Context<Self>) {
        let Some(foto) = self.mosaico.read(cx).foto(indice) else {
            return;
        };
        let Some(ordem) = self
            .lista
            .as_ref()
            .map(|lista| lista.fotos[indice].entrada.ordem)
        else {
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
        let (rotulo, outro) = match cx.tema().modo {
            Modo::Claro => ("Tema escuro", Modo::Escuro),
            Modo::Escuro => ("Tema claro", Modo::Claro),
        };
        let moldura = Moldura::nova(Placa::nova("album"), self.conteudo())
            .na_barra(
                ItemDeNavegacao::novo("tudo", Icone::Biblioteca, "Tudo")
                    .contagem(guardadas.to_string())
                    .estado(Estado::Ativo),
            )
            .ferramenta(self.busca.clone())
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
            cor: neutro::N300,
        }
    }

    fn miniatura(&self, _: usize) -> Option<Vec<u8>> {
        None
    }
}

pub fn abrir(biblioteca: PathBuf, fotos: PathBuf, cx: &mut App) {
    iniciar(cx, Marca::NEUTRA, Modo::Claro).expect("as fontes vêm no pacote");
    let abertura = cx.open_window(WindowOptions::default(), |janela, cx| {
        let tela = cx.new(|cx| Tela::nova(biblioteca, fotos, janela, cx));
        cx.new(|cx| Palco::novo(tela, janela, cx))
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
