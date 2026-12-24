use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{Context, ImageId, Window};
use rookery_tokens::{Color, duration};

use super::arrangement::Olhar;
use super::motions::{Adeus, Despedida, Fantasma, Mudanca, OndeEstava};
use super::{Acervo, Imagem, Mosaico};
use crate::image::Miniatura;
use crate::motion::clock::{agora, parado};
use crate::motion::playback::Marcha;
use crate::selection::Selecao;

const MAIOR_EXCLUSAO: usize = 12;

pub(super) struct Sobras {
    imagens: HashMap<usize, Miniatura>,
    onde_estava: OndeEstava,
}

impl Mosaico {
    pub(super) fn formar(
        &mut self,
        onde_estava: OndeEstava,
        depois: Duration,
        cx: &mut Context<Self>,
    ) {
        let olhar = Olhar {
            area: self.area,
            rolagem: self.rolagem,
        };
        self.mudanca = self
            .arranjo
            .take()
            .filter(|_| !parado(cx))
            .map(|antes| Mudanca {
                antes,
                olhar,
                onde_estava,
                desde: agora(cx) + depois,
            });
    }

    pub fn trocar_acervo(
        &mut self,
        acervo: Arc<dyn Acervo>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.soltar_distantes(&[], janela);
        self.interromper();
        self.receber(acervo, cx);
    }

    fn receber(&mut self, acervo: Arc<dyn Acervo>, cx: &mut Context<Self>) {
        self.acervo = acervo;
        self.lista += 1;
        self.arranjo = None;
        self.ancora = None;
        self.espera = None;
        self.laco = None;
        self.apertado = None;
        self.primeiro_visivel = None;
        self.em_destaque = None;
        self.vistos.clear();
        self.chegadas.esquecer();
        self.pousos.clear();
        self.fila.clear();
        self.trocar_selecao(Selecao::nenhuma(), cx);
    }

    fn guardar_imagens(&mut self, onde_estava: OndeEstava) {
        let imagens = self
            .imagens
            .drain()
            .filter_map(|(indice, imagem)| match imagem {
                Imagem::Pronta(imagem) => Some((indice, imagem)),
                Imagem::Abrindo { .. } | Imagem::Ausente => None,
            })
            .collect();
        self.sobras = Some(Sobras {
            imagens,
            onde_estava,
        });
    }

    pub fn rearrumar(
        &mut self,
        acervo: Arc<dyn Acervo>,
        onde_estava: impl Fn(usize) -> Option<usize> + 'static,
        cx: &mut Context<Self>,
    ) {
        let onde_estava: OndeEstava = Rc::new(onde_estava);
        self.interromper();
        self.guardar_imagens(Rc::clone(&onde_estava));
        self.formar(onde_estava, Duration::ZERO, cx);
        self.receber(acervo, cx);
    }

    pub fn excluir(
        &mut self,
        excluidos: &Selecao,
        acervo: Arc<dyn Acervo>,
        cx: &mut Context<Self>,
    ) {
        let anima = excluidos.quantos() <= MAIOR_EXCLUSAO && !parado(cx);
        let saem = |mosaico: &Self, indice: usize| {
            let novo = excluidos.sem_os_escolhidos(indice);
            let quadro = mosaico.acervo.quadro(indice);
            novo.is_none().then_some((Adeus::Desfiar, None, quadro.cor))
        };
        let fantasmas = if anima {
            self.despedir(saem)
        } else {
            Vec::new()
        };
        let da_escolha = excluidos.clone();
        let onde_estava: OndeEstava = Rc::new(move |novo| Some(da_escolha.onde_estava(novo)));
        self.guardar_imagens(Rc::clone(&onde_estava));
        self.despedida = (!fantasmas.is_empty()).then(|| Despedida {
            fantasmas,
            marcha: Marcha::nova(duration::CONTENT, agora(cx)),
            rolagem: self.rolagem,
            esconde_os_novos: false,
        });
        let espera = match self.despedida {
            Some(_) => duration::CONTENT,
            None => Duration::ZERO,
        };
        self.formar(onde_estava, espera, cx);
        if !anima {
            self.mudanca = None;
        }
        self.receber(acervo, cx);
    }

    pub fn farejar(
        &mut self,
        acervo: Arc<dyn Acervo>,
        onde_estava: impl Fn(usize) -> Option<usize>,
        cx: &mut Context<Self>,
    ) {
        let a_vista: HashSet<usize> = self.vistos.iter().map(|visto| visto.indice).collect();
        let ficam: HashMap<usize, usize> = (0..acervo.total())
            .filter_map(|novo| onde_estava(novo).map(|antigo| (antigo, novo)))
            .filter(|(antigo, _)| a_vista.contains(antigo))
            .collect();
        let fantasmas = if parado(cx) {
            Vec::new()
        } else {
            self.despedir(|mosaico, indice| {
                let novo = ficam.get(&indice).copied();
                let adeus = if novo.is_some() {
                    Adeus::Ficar
                } else {
                    Adeus::Cobrir
                };
                Some((adeus, novo, mosaico.acervo.quadro(indice).cor))
            })
        };
        self.interromper();
        let de_onde_vieram: HashMap<usize, usize> = ficam
            .into_iter()
            .map(|(antigo, novo)| (novo, antigo))
            .collect();
        self.guardar_imagens(Rc::new(move |novo| de_onde_vieram.get(&novo).copied()));
        self.despedida = (!fantasmas.is_empty()).then(|| Despedida {
            fantasmas,
            marcha: Marcha::nova(duration::CONTENT, agora(cx)),
            rolagem: 0.0,
            esconde_os_novos: true,
        });
        self.receber(acervo, cx);
        self.rolagem = 0.0;
    }

    fn despedir(
        &self,
        decidir: impl Fn(&Self, usize) -> Option<(Adeus, Option<usize>, Color)>,
    ) -> Vec<Fantasma> {
        self.vistos
            .iter()
            .filter_map(|visto| {
                let (adeus, novo, cor) = decidir(self, visto.indice)?;
                Some(Fantasma {
                    foto: visto.foto,
                    item: visto.item,
                    cor,
                    imagem: self.pronta(visto.indice),
                    adeus,
                    novo,
                })
            })
            .collect()
    }

    fn interromper(&mut self) {
        self.mudanca = None;
        let fantasmas = self
            .despedida
            .take()
            .into_iter()
            .flat_map(|despedida| despedida.fantasmas)
            .filter_map(|fantasma| fantasma.imagem);
        self.a_soltar.extend(fantasmas);
        if let Some(sobras) = self.sobras.take() {
            self.a_soltar.extend(sobras.imagens.into_values());
        }
    }

    pub(super) fn encerrar_movimentos(&mut self, cx: &Context<Self>) {
        let agora = agora(cx);
        self.pousos.retain(|_, marcha| !marcha.acabou(agora));
        self.mudanca.take_if(|mudanca| mudanca.acabou(agora));
        let despedida = self
            .despedida
            .take_if(|despedida| despedida.marcha.acabou(agora));
        let fantasmas = despedida
            .into_iter()
            .flat_map(|despedida| despedida.fantasmas)
            .filter_map(|fantasma| fantasma.imagem);
        self.a_soltar.extend(fantasmas);
    }

    fn placas_em_uso(&self) -> HashSet<ImageId> {
        let prontas = self.imagens.values().filter_map(|imagem| match imagem {
            Imagem::Pronta(imagem) => Some(imagem),
            Imagem::Abrindo { .. } | Imagem::Ausente => None,
        });
        let se_despedindo = self
            .despedida
            .iter()
            .flat_map(|despedida| &despedida.fantasmas)
            .filter_map(|fantasma| fantasma.imagem.as_ref());
        prontas
            .chain(se_despedindo)
            .map(|imagem| imagem.placa.id)
            .collect()
    }

    pub(super) fn aproveitar_sobras(&mut self, proximos: &[usize]) {
        let Some(mut sobras) = self.sobras.take() else {
            return;
        };
        for novo in proximos {
            let antigo = (sobras.onde_estava)(*novo);
            if let Some(imagem) = antigo.and_then(|antigo| sobras.imagens.remove(&antigo)) {
                self.imagens.insert(*novo, Imagem::Pronta(imagem));
            }
        }
        self.a_soltar.extend(sobras.imagens.into_values());
    }

    pub(super) fn soltar_sobras(&mut self, janela: &mut Window) {
        if self.a_soltar.is_empty() {
            return;
        }
        let em_uso = self.placas_em_uso();
        for imagem in self.a_soltar.drain(..) {
            if !em_uso.contains(&imagem.placa.id) {
                let _ja_saiu = janela.drop_image(imagem.placa);
            }
        }
    }
}
