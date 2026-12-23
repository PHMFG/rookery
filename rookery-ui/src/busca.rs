use gpui::prelude::FluentBuilder;
use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyBinding, ParentElement, Render, Role, SharedString, StatefulInteractiveElement,
    Styled, Subscription, Task, Toggled, Window, actions, canvas, div, px,
};
use rookery_tokens::{altura, curva, espaco, frente, raio, tempo};

use crate::aparencia::{ComTema, tinta};
use crate::campo::caixa;
use crate::dica::Dica;
use crate::editor::{Editor, EventoDoEditor};
use crate::icone::Icone;
use crate::medida;
use crate::movimento::compasso::{agora, na_batida, parado};
use crate::movimento::faixas::Celula;
use crate::movimento::frente::na_faixa;
use crate::movimento::marcha::Marcha;
use crate::movimento::pintura::{grade_de, pintar_celulas};
use crate::peca::{Peca, Uso, com_alvo_minimo};
use crate::teclado::Fechar;

const NOME_DO_MODO: &str = "Busca inteligente";

actions!(busca, [Procurar]);

pub(crate) fn ligar(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("cmd-f", Procurar, None)]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModoDeBusca {
    Texto,
    Inteligente,
}

impl ModoDeBusca {
    fn outro(self) -> Self {
        match self {
            Self::Texto => Self::Inteligente,
            Self::Inteligente => Self::Texto,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Procurou {
    pub texto: SharedString,
    pub modo: ModoDeBusca,
}

pub struct Busca {
    editor: Entity<Editor>,
    modo: ModoDeBusca,
    farejo: Option<Marcha>,
    espera: Option<Task<()>>,
    _escuta: Subscription,
}

impl EventEmitter<Procurou> for Busca {}

impl Focusable for Busca {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.focus_handle(cx)
    }
}

impl Busca {
    pub fn nova(exemplo: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let exemplo = exemplo.into();
        let editor = cx.new(|cx| {
            let mut editor = Editor::novo("Buscar".into(), Role::SearchInput, cx);
            editor.trocar_exemplo(exemplo, cx);
            editor
        });
        let escuta = cx.subscribe(&editor, |busca, _, evento, cx| match evento {
            EventoDoEditor::Mudou => busca.mudou(cx),
            EventoDoEditor::Confirmou => busca.procurar(cx),
        });
        Self {
            editor,
            modo: ModoDeBusca::Texto,
            farejo: None,
            espera: None,
            _escuta: escuta,
        }
    }

    pub fn texto<'a>(&self, cx: &'a App) -> &'a str {
        self.editor.read(cx).texto()
    }

    pub fn modo(&self) -> ModoDeBusca {
        self.modo
    }

    pub fn chamar(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let foco = self.focus_handle(cx);
        if foco.is_focused(janela) {
            self.trocar_modo(cx);
        } else {
            foco.focus(janela, cx);
            self.editor
                .update(cx, |editor, cx| editor.escolher_tudo(janela, cx));
        }
    }

    fn trocar_modo(&mut self, cx: &mut Context<Self>) {
        self.modo = self.modo.outro();
        cx.notify();
        if !self.texto(cx).is_empty() {
            self.procurar(cx);
        }
    }

    fn mudou(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        if self.modo == ModoDeBusca::Texto || self.texto(cx).is_empty() {
            self.procurar(cx);
            return;
        }
        self.espera = Some(cx.spawn(async move |busca, cx| {
            cx.background_executor()
                .timer(medida::ESPERA_DA_BUSCA)
                .await;
            let _busca_saiu = busca.update(cx, Self::procurar);
        }));
    }

    fn procurar(&mut self, cx: &mut Context<Self>) {
        self.espera = None;
        let fareja = self.modo == ModoDeBusca::Inteligente && !self.texto(cx).is_empty();
        self.farejo = (fareja && !parado(cx)).then(|| Marcha::nova(tempo::CONTEUDO, agora(cx)));
        cx.emit(Procurou {
            texto: self.texto(cx).to_owned().into(),
            modo: self.modo,
        });
    }

    fn ao_fechar(&mut self, _: &Fechar, janela: &mut Window, cx: &mut Context<Self>) {
        if self.texto(cx).is_empty() {
            cx.propagate();
        } else {
            self.editor
                .update(cx, |editor, cx| editor.limpar(janela, cx));
        }
    }

    fn faixa(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let marcha = self.farejo.filter(|marcha| !marcha.acabou(agora(cx)))?;
        let faixa = canvas(
            |_, _, _| (),
            move |area, (), janela, cx| {
                let agora = agora(cx);
                let percurso = grade_de(area).0 as f32 + 2.0 * frente::MEDIA;
                let meio = marcha.andado(curva::S, agora) * percurso - frente::MEDIA;
                let cor = cx.tema().fundo.controle_hover;
                let acesa = |celula: Celula| {
                    na_faixa(celula.coluna as f32 + 0.5 - meio, celula, frente::MEDIA)
                };
                pintar_celulas(area, raio::CONTROLE, cor, acesa, janela);
                na_batida(marcha.proxima(agora), janela, cx);
            },
        );
        Some(faixa.absolute().inset(px(0.0)))
    }

    fn botao_do_modo(&self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = cx.tema();
        let ativo = self.modo == ModoDeBusca::Inteligente;
        let botao = Peca::nova("modo", Role::Button, NOME_DO_MODO, raio::CELULA)
            .recuar_anel((medida::ALVO_MINIMO - altura::CHIP) / 2.0)
            .montar(div(), &Uso::Livre, janela, cx)
            .aria_toggled(if ativo { Toggled::True } else { Toggled::False })
            .flex_none()
            .tooltip_show_delay(Dica::espera(cx))
            .tooltip(Dica::nova(NOME_DO_MODO).atalho("⌘F").ao_passar())
            .on_click(cx.listener(|busca, _, _, cx| busca.trocar_modo(cx)))
            .child(
                div()
                    .size(px(altura::CHIP))
                    .rounded(px(raio::CELULA))
                    .map(|botao| {
                        if ativo {
                            botao
                                .bg(tinta(tema.acento))
                                .child(Icone::Significado.cheio().desenhar(tema.sobre_acento))
                        } else {
                            botao
                                .hover(|botao| botao.bg(tinta(tema.fundo.controle_hover)))
                                .child(Icone::Significado.desenhar(tema.texto.medio))
                        }
                    }),
            );
        com_alvo_minimo(botao, altura::CHIP)
    }
}

impl Render for Busca {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = cx.tema();
        let foco = self.focus_handle(cx);
        let inteligente = self.modo == ModoDeBusca::Inteligente;
        let (icone, cor) = if inteligente {
            (Icone::Significado, tema.texto_acento)
        } else {
            (Icone::Buscar, tema.texto.medio)
        };
        caixa(&foco, &Uso::Livre, janela, cx)
            .when(inteligente, |caixa| caixa.bg(tinta(tema.suave)))
            .min_w(px(medida::BUSCA_MINIMA))
            .max_w(px(medida::BUSCA_MAXIMA))
            .px(px(espaco::E4))
            .on_action(cx.listener(Self::ao_fechar))
            .children(self.faixa(cx))
            .child(icone.desenhar(cor))
            .child(self.editor.clone())
            .child(self.botao_do_modo(janela, cx))
    }
}
