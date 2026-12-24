use std::ops::RangeInclusive;

use gpui::{
    Action, App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyBinding, ParentElement, Render, Role, SharedString, Styled,
    Subscription, Window, div,
};

use crate::text_field::{Campo, EventoDoCampo};

const CONTEXTO: &str = "CampoNumerico";
const PASSO_LARGO: i64 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = campo_numerico, no_json)]
struct Somar(i64);

pub(crate) fn ligar(cx: &mut App) {
    cx.bind_keys(
        [
            ("up", 1),
            ("down", -1),
            ("shift-up", PASSO_LARGO),
            ("shift-down", -PASSO_LARGO),
        ]
        .map(|(teclas, passo)| {
            KeyBinding::new(teclas, Somar(passo), Some("CampoNumerico > Editor"))
        }),
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrocouNumero(pub i64);

pub struct CampoNumerico {
    campo: Entity<Campo>,
    limites: RangeInclusive<i64>,
    numero: i64,
    _escutas: [Subscription; 2],
}

impl EventEmitter<TrocouNumero> for CampoNumerico {}

impl Focusable for CampoNumerico {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.campo.focus_handle(cx)
    }
}

impl CampoNumerico {
    pub fn novo(
        nome: impl Into<SharedString>,
        numero: i64,
        limites: RangeInclusive<i64>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let numero = dentro(numero, &limites);
        let nome = nome.into();
        let campo = cx.new(|cx| {
            Campo::com_papel(nome, Role::NumberInput, cx).com_texto(&numero.to_string(), cx)
        });
        let foco = campo.focus_handle(cx);
        let escutas = [
            cx.subscribe(&campo, |numerico, _, evento, cx| match evento {
                EventoDoCampo::Mudou => {}
                EventoDoCampo::Confirmou => numerico.aceitar(cx),
            }),
            cx.on_blur(&foco, janela, |numerico, _, cx| numerico.aceitar(cx)),
        ];
        Self {
            campo,
            limites,
            numero,
            _escutas: escutas,
        }
    }

    pub fn numero(&self) -> i64 {
        self.numero
    }

    pub fn trocar_numero(&mut self, numero: i64, cx: &mut Context<Self>) {
        self.numero = dentro(numero, &self.limites);
        self.escrever(cx);
    }

    fn escrever(&mut self, cx: &mut Context<Self>) {
        let texto = self.numero.to_string();
        self.campo
            .update(cx, |campo, cx| campo.trocar_texto(&texto, cx));
    }

    fn escrito(&self, cx: &App) -> Option<i64> {
        self.campo.read(cx).texto(cx).trim().parse().ok()
    }

    fn aceitar(&mut self, cx: &mut Context<Self>) {
        self.mudar_para(self.escrito(cx).unwrap_or(self.numero), cx);
    }

    fn somar(&mut self, soma: &Somar, _janela: &mut Window, cx: &mut Context<Self>) {
        let base = self.escrito(cx).unwrap_or(self.numero);
        self.mudar_para(base.saturating_add(soma.0), cx);
    }

    fn mudar_para(&mut self, numero: i64, cx: &mut Context<Self>) {
        let antes = self.numero;
        self.trocar_numero(numero, cx);
        if self.numero != antes {
            cx.emit(TrocouNumero(self.numero));
        }
    }
}

fn dentro(numero: i64, limites: &RangeInclusive<i64>) -> i64 {
    numero.min(*limites.end()).max(*limites.start())
}

impl Render for CampoNumerico {
    fn render(&mut self, _janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context(CONTEXTO)
            .w_full()
            .on_action(cx.listener(Self::somar))
            .child(self.campo.clone())
    }
}
