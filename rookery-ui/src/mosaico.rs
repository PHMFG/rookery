use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use gpui::{
    App, Bounds, Context, Corners, Entity, InteractiveElement, IntoElement, ParentElement, Pixels,
    Render, ScrollEvent, Size, Styled, Task, Window, canvas, div, fill, point, px, size,
};
use rookery_tokens::{Cor, espaco, raio};

use crate::aparencia::tinta;
use crate::disposicao::{Disposicao, Lugar};
use crate::imagem::{self, Miniatura};

const COLUNA_MINIMA: f32 = 184.0;
const MARGEM: f64 = espaco::E12 as f64;
const TELAS_DE_FOLGA: f64 = 0.5;
const LINHA_DA_RODA: f32 = 40.0;
const ABERTURAS_POR_VEZ: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quadro {
    pub largura: f32,
    pub altura: f32,
    pub cor: Cor,
}

pub trait Acervo: Send + Sync + 'static {
    fn total(&self) -> usize;
    fn quadro(&self, indice: usize) -> Quadro;
    fn miniatura(&self, indice: usize) -> Option<Vec<u8>>;
}

enum Imagem {
    Abrindo { _tarefa: Task<()> },
    Pronta(Miniatura),
    Ausente,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Contagem {
    pub visiveis: usize,
    pub visiveis_prontas: usize,
    pub na_memoria: usize,
}

struct Pintura {
    lugar: Bounds<Pixels>,
    cor: Cor,
    imagem: Option<Miniatura>,
}

pub struct Mosaico {
    acervo: Arc<dyn Acervo>,
    disposicao: Option<(Pixels, Disposicao)>,
    imagens: HashMap<usize, Imagem>,
    fila: VecDeque<usize>,
    altura_da_janela: f64,
    rolagem: f64,
    contagem: Contagem,
}

impl Mosaico {
    pub fn novo(acervo: Arc<dyn Acervo>) -> Self {
        Self {
            acervo,
            disposicao: None,
            imagens: HashMap::new(),
            fila: VecDeque::new(),
            altura_da_janela: 0.0,
            rolagem: 0.0,
            contagem: Contagem::default(),
        }
    }

    pub fn trocar_acervo(
        &mut self,
        acervo: Arc<dyn Acervo>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.soltar_distantes(&[], janela);
        self.acervo = acervo;
        self.disposicao = None;
        cx.notify();
    }

    pub fn contagem(&self) -> Contagem {
        self.contagem
    }

    pub fn rolagem(&self) -> f64 {
        self.rolagem
    }

    pub fn rolagem_maxima(&self) -> f64 {
        let altura = self
            .disposicao
            .as_ref()
            .map_or(0.0, |(_, disposicao)| disposicao.altura());
        (altura + 2.0 * MARGEM - self.altura_da_janela).max(0.0)
    }

    pub fn rolar_ate(&mut self, posicao: f64, cx: &mut Context<Self>) {
        let nova = posicao.clamp(0.0, self.rolagem_maxima());
        if nova != self.rolagem {
            self.rolagem = nova;
            cx.notify();
        }
    }

    fn rodar(&mut self, evento: &ScrollEvent, _janela: &mut Window, cx: &mut Context<Self>) {
        let passo = evento.delta.pixel_delta(px(LINHA_DA_RODA)).y;
        self.rolar_ate(self.rolagem - f64::from(f32::from(passo)), cx);
    }

    fn arrumar(
        &mut self,
        area: Bounds<Pixels>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Pintura> {
        self.medir(area.size);
        let Some((_, disposicao)) = &self.disposicao else {
            return Vec::new();
        };
        let inicio = self.rolagem - MARGEM;
        let fim = inicio + self.altura_da_janela;
        let folga = self.altura_da_janela * TELAS_DE_FOLGA;
        let visiveis: Vec<Lugar> = disposicao.na_faixa(inicio..fim).collect();
        let proximos: Vec<usize> = disposicao
            .na_faixa(inicio - folga..fim + folga)
            .map(|lugar| lugar.indice)
            .collect();
        self.soltar_distantes(&proximos, janela);
        self.fila = visiveis
            .iter()
            .map(|lugar| lugar.indice)
            .chain(proximos)
            .collect();
        self.abrir_da_fila(cx);
        let pinturas: Vec<Pintura> = visiveis
            .iter()
            .map(|lugar| self.pintura(lugar, area))
            .collect();
        self.contagem = Contagem {
            visiveis: pinturas.len(),
            visiveis_prontas: pinturas.iter().filter(|p| p.imagem.is_some()).count(),
            na_memoria: self.imagens.len(),
        };
        pinturas
    }

    fn medir(&mut self, area: Size<Pixels>) {
        self.altura_da_janela = f64::from(f32::from(area.height));
        if self
            .disposicao
            .as_ref()
            .is_some_and(|(largura, _)| *largura == area.width)
        {
            return;
        }
        let proporcoes = (0..self.acervo.total()).map(|indice| {
            let quadro = self.acervo.quadro(indice);
            quadro.altura / quadro.largura
        });
        let largura = f32::from(area.width) - 2.0 * espaco::E12;
        let disposicao = Disposicao::calcular(proporcoes, largura, COLUNA_MINIMA, espaco::E12);
        self.disposicao = Some((area.width, disposicao));
        self.rolagem = self.rolagem.min(self.rolagem_maxima());
    }

    fn soltar_distantes(&mut self, proximos: &[usize], janela: &mut Window) {
        let distantes = self
            .imagens
            .extract_if(|indice, _| !proximos.contains(indice));
        for (_, imagem) in distantes {
            if let Imagem::Pronta(imagem) = imagem {
                let _ja_saiu = janela.drop_image(imagem.placa);
            }
        }
    }

    fn abrir_da_fila(&mut self, cx: &mut Context<Self>) {
        let mut abrindo = self
            .imagens
            .values()
            .filter(|imagem| matches!(imagem, Imagem::Abrindo { .. }))
            .count();
        while abrindo < ABERTURAS_POR_VEZ
            && let Some(indice) = self.fila.pop_front()
        {
            if !self.imagens.contains_key(&indice) {
                let tarefa = self.abrir(indice, cx);
                self.imagens
                    .insert(indice, Imagem::Abrindo { _tarefa: tarefa });
                abrindo += 1;
            }
        }
    }

    fn abrir(&self, indice: usize, cx: &mut Context<Self>) -> Task<()> {
        let acervo = Arc::clone(&self.acervo);
        let leitura = cx
            .background_executor()
            .spawn(async move { imagem::abrir(&acervo.miniatura(indice)?) });
        cx.spawn(async move |mosaico, cx| {
            let imagem = leitura.await.map_or(Imagem::Ausente, Imagem::Pronta);
            let _janela_fechou = mosaico.update(cx, |mosaico, cx| {
                mosaico.imagens.insert(indice, imagem);
                mosaico.abrir_da_fila(cx);
                cx.notify();
            });
        })
    }

    fn pintura(&self, lugar: &Lugar, area: Bounds<Pixels>) -> Pintura {
        let topo = (lugar.topo - self.rolagem) as f32 + espaco::E12;
        let origem = area.origin + point(px(lugar.x + espaco::E12), px(topo));
        Pintura {
            lugar: Bounds::new(origem, size(px(lugar.largura), px(lugar.altura))),
            cor: self.acervo.quadro(lugar.indice).cor,
            imagem: match self.imagens.get(&lugar.indice) {
                Some(Imagem::Pronta(imagem)) => Some(imagem.clone()),
                Some(Imagem::Abrindo { .. } | Imagem::Ausente) | None => None,
            },
        }
    }
}

impl Render for Mosaico {
    fn render(&mut self, _janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mosaico = cx.entity();
        div()
            .size_full()
            .overflow_hidden()
            .on_scroll(cx.listener(Self::rodar))
            .child(
                canvas(
                    move |area, janela, cx| arrumar(&mosaico, area, janela, cx),
                    |_, pinturas, janela, _| pintar(pinturas, janela),
                )
                .size_full(),
            )
    }
}

fn arrumar(
    mosaico: &Entity<Mosaico>,
    area: Bounds<Pixels>,
    janela: &mut Window,
    cx: &mut App,
) -> Vec<Pintura> {
    mosaico.update(cx, |mosaico, cx| mosaico.arrumar(area, janela, cx))
}

fn pintar(pinturas: Vec<Pintura>, janela: &mut Window) {
    let cantos = Corners::all(px(raio::CONTROLE));
    for pintura in pinturas {
        match pintura.imagem {
            Some(imagem) => {
                let placa = imagem.placa_em(pintura.lugar);
                let _sem_espaco_na_gpu =
                    janela.paint_image(pintura.lugar, placa, cantos, imagem.placa, 0, false);
            }
            None => janela.paint_quad(fill(pintura.lugar, tinta(pintura.cor)).corner_radii(cantos)),
        }
    }
}
