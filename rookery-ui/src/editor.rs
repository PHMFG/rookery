use std::ops::Range;
use std::rc::Rc;

use gpui::accesskit::ActionData;
use gpui::prelude::FluentBuilder;
use gpui::{
    AccessibleAction, Action, AnyElement, App, AvailableSpace, Bounds, ClipboardItem, ContentMask,
    Context, CursorStyle, Element, ElementId, ElementInputHandler, Entity, EntityInputHandler,
    EventEmitter, FocusHandle, Focusable, GlobalElementId, InspectorElementId, InteractiveElement,
    IntoElement, KeyBinding, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, Point, Render, Role, ScrollHandle, SharedString, Size,
    StatefulInteractiveElement, Style, Styled, TextRun, UTF16Selection, UnderlineStyle, Window,
    actions, div, fill, point, px, relative, size,
};
use rookery_tokens::{Color, space, stroke, text};

use crate::appearance::{ComTema, com_estilo, tinta};
use crate::control::Uso;
use crate::editing::{Alcance, Alvo, Edicao, Linhas};
use crate::keyboard::Confirmar;
use crate::shaped_text::{Letra, Moldado};

const CONTEXTO: &str = "Editor";
const CONTEXTO_DE_VARIAS: &str = "Editor Paragrafos";
const EM_VARIAS: &str = "Editor && Paragrafos";

actions!(
    editor,
    [EscolherTudo, Copiar, Recortar, Colar, Desfazer, Refazer]
);

actions!(paragrafos, [NovaLinha]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Passo {
    Acima,
    Abaixo,
    InicioDaLinha,
    FimDaLinha,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = paragrafos, no_json)]
struct AndarNaTela {
    passo: Passo,
    alcance: Alcance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = paragrafos, no_json)]
struct ApagarNaTela {
    passo: Passo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = editor, no_json)]
struct Andar {
    alvo: Alvo,
    alcance: Alcance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = editor, no_json)]
struct Apagar {
    alvo: Alvo,
}

pub(crate) fn ligar(cx: &mut App) {
    for (mover, estender, alvo) in [
        ("left", "shift-left", Alvo::LetraAnterior),
        ("right", "shift-right", Alvo::LetraSeguinte),
        ("alt-left", "alt-shift-left", Alvo::PalavraAnterior),
        ("alt-right", "alt-shift-right", Alvo::PalavraSeguinte),
        ("cmd-left", "cmd-shift-left", Alvo::Inicio),
        ("cmd-right", "cmd-shift-right", Alvo::Fim),
        ("up", "shift-up", Alvo::Inicio),
        ("down", "shift-down", Alvo::Fim),
        ("home", "shift-home", Alvo::Inicio),
        ("end", "shift-end", Alvo::Fim),
        ("ctrl-a", "ctrl-shift-a", Alvo::Inicio),
        ("ctrl-e", "ctrl-shift-e", Alvo::Fim),
        ("ctrl-b", "ctrl-shift-b", Alvo::LetraAnterior),
        ("ctrl-f", "ctrl-shift-f", Alvo::LetraSeguinte),
    ] {
        cx.bind_keys(
            [(mover, Alcance::Mover), (estender, Alcance::Estender)].map(|(teclas, alcance)| {
                KeyBinding::new(teclas, Andar { alvo, alcance }, Some(CONTEXTO))
            }),
        );
    }
    for (teclas, alvo) in [
        ("backspace", Alvo::LetraAnterior),
        ("shift-backspace", Alvo::LetraAnterior),
        ("ctrl-h", Alvo::LetraAnterior),
        ("delete", Alvo::LetraSeguinte),
        ("ctrl-d", Alvo::LetraSeguinte),
        ("alt-backspace", Alvo::PalavraAnterior),
        ("alt-delete", Alvo::PalavraSeguinte),
        ("cmd-backspace", Alvo::Inicio),
        ("ctrl-k", Alvo::Fim),
    ] {
        cx.bind_keys([KeyBinding::new(teclas, Apagar { alvo }, Some(CONTEXTO))]);
    }
    cx.bind_keys([
        KeyBinding::new("cmd-a", EscolherTudo, Some(CONTEXTO)),
        KeyBinding::new("cmd-c", Copiar, Some(CONTEXTO)),
        KeyBinding::new("cmd-x", Recortar, Some(CONTEXTO)),
        KeyBinding::new("cmd-v", Colar, Some(CONTEXTO)),
        KeyBinding::new("cmd-z", Desfazer, Some(CONTEXTO)),
        KeyBinding::new("cmd-shift-z", Refazer, Some(CONTEXTO)),
        KeyBinding::new("enter", Confirmar, Some(CONTEXTO)),
    ]);
    ligar_varias_linhas(cx);
}

fn ligar_varias_linhas(cx: &mut App) {
    for (mover, estender, passo) in [
        ("up", "shift-up", Passo::Acima),
        ("down", "shift-down", Passo::Abaixo),
        ("home", "shift-home", Passo::InicioDaLinha),
        ("end", "shift-end", Passo::FimDaLinha),
        ("cmd-left", "cmd-shift-left", Passo::InicioDaLinha),
        ("cmd-right", "cmd-shift-right", Passo::FimDaLinha),
        ("ctrl-a", "ctrl-shift-a", Passo::InicioDaLinha),
        ("ctrl-e", "ctrl-shift-e", Passo::FimDaLinha),
    ] {
        cx.bind_keys(
            [(mover, Alcance::Mover), (estender, Alcance::Estender)].map(|(teclas, alcance)| {
                KeyBinding::new(teclas, AndarNaTela { passo, alcance }, Some(EM_VARIAS))
            }),
        );
    }
    for (mover, estender, alvo) in [
        ("cmd-up", "cmd-shift-up", Alvo::Inicio),
        ("cmd-down", "cmd-shift-down", Alvo::Fim),
    ] {
        cx.bind_keys(
            [(mover, Alcance::Mover), (estender, Alcance::Estender)].map(|(teclas, alcance)| {
                KeyBinding::new(teclas, Andar { alvo, alcance }, Some(EM_VARIAS))
            }),
        );
    }
    for (teclas, passo) in [
        ("cmd-backspace", Passo::InicioDaLinha),
        ("ctrl-k", Passo::FimDaLinha),
    ] {
        cx.bind_keys([KeyBinding::new(
            teclas,
            ApagarNaTela { passo },
            Some(EM_VARIAS),
        )]);
    }
    cx.bind_keys([
        KeyBinding::new("enter", NovaLinha, Some(EM_VARIAS)),
        KeyBinding::new("shift-enter", NovaLinha, Some(EM_VARIAS)),
        KeyBinding::new("cmd-enter", Confirmar, Some(EM_VARIAS)),
    ]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EventoDoEditor {
    Mudou,
    Confirmou,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mouse {
    Solto,
    Escolhendo,
}

struct Desenho {
    texto: Moldado,
    area: Bounds<Pixels>,
}

pub(crate) struct Pendurada {
    pub conteudo: AnyElement,
    pub descricao: SharedString,
}

type AoPendurar = Rc<dyn Fn(&mut Window, &mut App) -> Option<Pendurada>>;

pub(crate) struct Editor {
    foco: FocusHandle,
    papel: Role,
    nome: SharedString,
    descricao: Option<SharedString>,
    exemplo: SharedString,
    edicao: Edicao,
    linhas: Linhas,
    uso: Uso,
    mouse: Mouse,
    recuo: Pixels,
    coluna: Option<Pixels>,
    rolagem: ScrollHandle,
    seguir_cursor: bool,
    desenho: Option<Desenho>,
    ao_pendurar: Option<AoPendurar>,
}

impl EventEmitter<EventoDoEditor> for Editor {}

impl Focusable for Editor {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.foco.clone()
    }
}

impl Editor {
    pub fn novo(nome: SharedString, papel: Role, cx: &mut Context<Self>) -> Self {
        Self::com_linhas(nome, papel, Linhas::Uma, cx)
    }

    pub fn com_linhas(
        nome: SharedString,
        papel: Role,
        linhas: Linhas,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            foco: cx.focus_handle().tab_stop(true),
            papel,
            nome,
            descricao: None,
            exemplo: SharedString::default(),
            edicao: Edicao::nova("", linhas),
            linhas,
            uso: Uso::Livre,
            mouse: Mouse::Solto,
            recuo: Pixels::ZERO,
            coluna: None,
            rolagem: ScrollHandle::new(),
            seguir_cursor: false,
            desenho: None,
            ao_pendurar: None,
        }
    }

    pub fn pendurar(
        &mut self,
        conteudo: impl Fn(&mut Window, &mut App) -> Option<Pendurada> + 'static,
    ) {
        self.ao_pendurar = Some(Rc::new(conteudo));
    }

    pub fn compondo(&self) -> bool {
        self.edicao.composicao().is_some()
    }

    pub fn foco(&self) -> &FocusHandle {
        &self.foco
    }

    pub fn rolagem(&self) -> &ScrollHandle {
        &self.rolagem
    }

    pub fn texto(&self) -> &str {
        self.edicao.texto()
    }

    pub fn trocar_exemplo(&mut self, exemplo: SharedString, cx: &mut Context<Self>) {
        self.exemplo = exemplo;
        cx.notify();
    }

    pub fn trocar_descricao(&mut self, descricao: Option<SharedString>, cx: &mut Context<Self>) {
        self.descricao = descricao;
        cx.notify();
    }

    pub fn trocar_uso(&mut self, uso: Uso, cx: &mut Context<Self>) {
        self.uso = uso;
        cx.notify();
    }

    pub fn trocar_texto(&mut self, texto: &str, cx: &mut Context<Self>) {
        if self.edicao.texto() != texto {
            self.edicao = Edicao::nova(texto, self.linhas);
            cx.notify();
        }
    }

    pub fn limpar(&mut self, janela: &Window, cx: &mut Context<Self>) {
        self.edicao.escolher_tudo();
        self.edicao.apagar(Alvo::Inicio);
        self.mudou(janela, cx);
    }

    pub fn escolher_tudo(&mut self, janela: &Window, cx: &mut Context<Self>) {
        self.edicao.escolher_tudo();
        self.andou(janela, cx);
    }

    fn mudou(&mut self, janela: &Window, cx: &mut Context<Self>) {
        self.coluna = None;
        self.seguir_cursor = true;
        janela.notify_text_input_changed(&self.foco);
        cx.emit(EventoDoEditor::Mudou);
        cx.notify();
    }

    fn andou(&mut self, janela: &Window, cx: &mut Context<Self>) {
        self.seguir_cursor = true;
        janela.notify_text_selection_changed(&self.foco);
        cx.notify();
    }

    fn andar(&mut self, acao: &Andar, janela: &mut Window, cx: &mut Context<Self>) {
        self.coluna = None;
        self.edicao.mover(acao.alvo, acao.alcance);
        self.andou(janela, cx);
    }

    fn destino_na_tela(&mut self, passo: Passo) -> Option<usize> {
        let texto = &self.desenho.as_ref()?.texto;
        let cursor = self.edicao.cursor();
        let lugar = texto.lugar_de(cursor);
        let coluna = self.coluna.unwrap_or(lugar.x);
        let destino = match passo {
            Passo::InicioDaLinha => texto.na_mesma_linha(cursor).start,
            Passo::FimDaLinha => texto.na_mesma_linha(cursor).end,
            Passo::Acima if lugar.y <= Pixels::ZERO => 0,
            Passo::Acima => texto.indice_em(point(coluna, lugar.y - texto.linha())),
            Passo::Abaixo if lugar.y + texto.linha() * 1.5 > texto.tamanho().height => {
                self.edicao.texto().len()
            }
            Passo::Abaixo => texto.indice_em(point(coluna, lugar.y + texto.linha())),
        };
        self.coluna = matches!(passo, Passo::Acima | Passo::Abaixo).then_some(coluna);
        Some(destino)
    }

    fn andar_na_tela(&mut self, acao: &AndarNaTela, janela: &mut Window, cx: &mut Context<Self>) {
        if let Some(destino) = self.destino_na_tela(acao.passo) {
            self.edicao.ir_para(destino, acao.alcance);
            self.andou(janela, cx);
        }
    }

    fn apagar_na_tela(&mut self, acao: &ApagarNaTela, janela: &mut Window, cx: &mut Context<Self>) {
        if self.edicao.selecao().is_empty()
            && let Some(destino) = self.destino_na_tela(acao.passo)
        {
            self.edicao.ir_para(destino, Alcance::Estender);
        }
        let sentido = match acao.passo {
            Passo::Acima | Passo::InicioDaLinha => Alvo::LetraAnterior,
            Passo::Abaixo | Passo::FimDaLinha => Alvo::LetraSeguinte,
        };
        self.edicao.apagar(sentido);
        self.mudou(janela, cx);
    }

    fn nova_linha(&mut self, _: &NovaLinha, janela: &mut Window, cx: &mut Context<Self>) {
        self.edicao.escrever(None, "\n");
        self.mudou(janela, cx);
    }

    fn apagar(&mut self, acao: &Apagar, janela: &mut Window, cx: &mut Context<Self>) {
        self.edicao.apagar(acao.alvo);
        self.mudou(janela, cx);
    }

    fn ao_escolher_tudo(&mut self, _: &EscolherTudo, janela: &mut Window, cx: &mut Context<Self>) {
        self.escolher_tudo(janela, cx);
    }

    fn copiar(&mut self, _: &Copiar, _janela: &mut Window, cx: &mut Context<Self>) {
        let escolhido = self.edicao.escolhido();
        if !escolhido.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(escolhido.to_owned()));
        }
    }

    fn recortar(&mut self, _: &Recortar, janela: &mut Window, cx: &mut Context<Self>) {
        self.copiar(&Copiar, janela, cx);
        if !self.edicao.escolhido().is_empty() {
            self.edicao.colar("");
            self.mudou(janela, cx);
        }
    }

    fn colar(&mut self, _: &Colar, janela: &mut Window, cx: &mut Context<Self>) {
        if let Some(texto) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.edicao.colar(&texto);
            self.mudou(janela, cx);
        }
    }

    fn desfazer(&mut self, _: &Desfazer, janela: &mut Window, cx: &mut Context<Self>) {
        if self.edicao.desfazer() {
            self.mudou(janela, cx);
        }
    }

    fn refazer(&mut self, _: &Refazer, janela: &mut Window, cx: &mut Context<Self>) {
        if self.edicao.refazer() {
            self.mudou(janela, cx);
        }
    }

    fn confirmar(&mut self, _: &Confirmar, _janela: &mut Window, cx: &mut Context<Self>) {
        cx.emit(EventoDoEditor::Confirmou);
        cx.propagate();
    }

    fn apertar(&mut self, evento: &MouseDownEvent, janela: &mut Window, cx: &mut Context<Self>) {
        let posicao = self.posicao_em(evento.position);
        self.coluna = None;
        match (evento.click_count, evento.modifiers.shift) {
            (2, _) => self.edicao.escolher_palavra(posicao),
            (3.., _) => self.edicao.escolher_tudo(),
            (_, true) => self.edicao.ir_para(posicao, Alcance::Estender),
            (_, false) => self.edicao.ir_para(posicao, Alcance::Mover),
        }
        self.mouse = Mouse::Escolhendo;
        self.andou(janela, cx);
    }

    fn arrastar(&mut self, ate: Point<Pixels>, janela: &Window, cx: &mut Context<Self>) {
        let posicao = self.posicao_em(ate);
        self.edicao.ir_para(posicao, Alcance::Estender);
        self.andou(janela, cx);
    }

    fn posicao_em(&self, ponto: Point<Pixels>) -> usize {
        self.desenho.as_ref().map_or(0, |desenho| {
            let dentro = ponto - desenho.area.origin + point(self.recuo, Pixels::ZERO);
            desenho
                .texto
                .indice_em(dentro)
                .min(self.edicao.texto().len())
        })
    }

    fn acompanhar_cursor(
        &mut self,
        texto: &Moldado,
        area: Bounds<Pixels>,
        janela: &Window,
        cx: &mut Context<Self>,
    ) {
        let cursor = texto.lugar_de(self.edicao.cursor());
        if self.linhas == Linhas::Varias {
            if std::mem::take(&mut self.seguir_cursor) {
                self.rolar_ate_o_cursor(area.top() + cursor.y, texto.linha(), cx);
            }
            return;
        }
        if !self.foco.is_focused(janela) {
            self.recuo = Pixels::ZERO;
            return;
        }
        let traco = px(stroke::BRAND);
        let maximo = (texto.tamanho().width + traco - area.size.width).max(Pixels::ZERO);
        self.recuo = self
            .recuo
            .max(cursor.x + traco - area.size.width)
            .min(cursor.x)
            .clamp(Pixels::ZERO, maximo);
    }

    fn rolar_ate_o_cursor(&self, topo: Pixels, altura: Pixels, cx: &mut Context<Self>) {
        let vista = self.rolagem.bounds();
        let falta = if topo < vista.top() {
            vista.top() - topo
        } else {
            (vista.bottom() - topo - altura).min(Pixels::ZERO)
        };
        if falta != Pixels::ZERO && vista.size.height > Pixels::ZERO {
            let atual = self.rolagem.offset();
            self.rolagem.set_offset(point(atual.x, atual.y + falta));
            cx.notify();
        }
    }

    fn formar(&self, largura: Pixels, letra: &Letra, janela: &Window, cx: &App) -> Moldado {
        let tema = cx.tema();
        let vazio = self.edicao.texto().is_empty();
        let conteudo = if vazio {
            self.exemplo.clone()
        } else {
            SharedString::from(self.edicao.texto().to_owned())
        };
        let trechos = if vazio {
            vec![trecho(conteudo.len(), tema.text.weak, letra)]
        } else {
            self.trechos(letra, janela, cx)
        };
        let quebra = match self.linhas {
            Linhas::Uma => None,
            Linhas::Varias => Some((largura - px(stroke::BRAND)).max(px(1.0))),
        };
        Moldado::novo(conteudo, &trechos, quebra, letra, janela)
    }

    fn trechos(&self, letra: &Letra, janela: &Window, cx: &App) -> Vec<TextRun> {
        let tema = cx.tema();
        let escolhida = self.edicao.selecao();
        let composta = self.edicao.composicao().unwrap_or_default();
        let mut cortes = vec![
            0,
            escolhida.start,
            escolhida.end,
            composta.start,
            composta.end,
            self.edicao.texto().len(),
        ];
        cortes.sort_unstable();
        cortes.dedup();
        cortes
            .windows(2)
            .map(|corte| {
                let cor = if escolhida.contains(&corte[0]) && janela.is_window_active() {
                    tema.on_accent
                } else {
                    tema.text.strong
                };
                let mut trecho = trecho(corte[1] - corte[0], cor, letra);
                if composta.contains(&corte[0]) {
                    trecho.underline = Some(UnderlineStyle {
                        color: Some(tinta(cor)),
                        thickness: px(stroke::THIN),
                        wavy: false,
                    });
                }
                trecho
            })
            .collect()
    }
}

fn trecho(tamanho: usize, cor: Color, letra: &Letra) -> TextRun {
    TextRun {
        len: tamanho,
        font: letra.fonte.clone(),
        color: tinta(cor),
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

impl EntityInputHandler for Editor {
    fn text_for_range(
        &mut self,
        faixa: Range<usize>,
        ajustada: &mut Option<Range<usize>>,
        _janela: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let faixa = self.edicao.faixa_de_utf16(&faixa);
        ajustada.replace(self.edicao.faixa_em_utf16(&faixa));
        Some(self.edicao.texto()[faixa].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _ignorar_desativado: bool,
        _janela: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.edicao.faixa_em_utf16(&self.edicao.selecao()),
            reversed: self.edicao.cursor_no_inicio(),
        })
    }

    fn marked_text_range(
        &self,
        _janela: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.edicao
            .composicao()
            .map(|faixa| self.edicao.faixa_em_utf16(&faixa))
    }

    fn unmark_text(&mut self, _janela: &mut Window, cx: &mut Context<Self>) {
        self.edicao.encerrar_composicao();
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        faixa: Option<Range<usize>>,
        texto: &str,
        _janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let so_controle = !texto.is_empty() && texto.chars().all(char::is_control);
        if so_controle || !self.uso.livre() {
            return;
        }
        let faixa = faixa.map(|faixa| self.edicao.faixa_de_utf16(&faixa));
        self.edicao.escrever(faixa, texto);
        cx.emit(EventoDoEditor::Mudou);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        faixa: Option<Range<usize>>,
        texto: &str,
        escolhida: Option<Range<usize>>,
        _janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.uso.livre() {
            return;
        }
        let faixa = faixa.map(|faixa| self.edicao.faixa_de_utf16(&faixa));
        self.edicao.compor(faixa, texto, escolhida);
        cx.emit(EventoDoEditor::Mudou);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        faixa: Range<usize>,
        area: Bounds<Pixels>,
        _janela: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let texto = &self.desenho.as_ref()?.texto;
        let faixa = self.edicao.faixa_de_utf16(&faixa);
        let inicio = area.origin - point(self.recuo, Pixels::ZERO);
        let primeira = texto.faixas(&faixa, area.size.width).into_iter().next()?;
        Some(primeira + inicio)
    }

    fn character_index_for_point(
        &mut self,
        ponto: Point<Pixels>,
        _janela: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let posicao = self.posicao_em(ponto);
        Some(self.edicao.faixa_em_utf16(&(0..posicao)).end)
    }

    fn set_selected_text_range(
        &mut self,
        faixa: Range<usize>,
        _janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edicao.escolher(self.edicao.faixa_de_utf16(&faixa));
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _janela: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let tudo = 0..self.edicao.texto().len();
        Some(self.edicao.faixa_em_utf16(&tudo).end)
    }

    fn accepts_text_input(&self, _janela: &mut Window, _cx: &mut Context<Self>) -> bool {
        self.uso.livre()
    }
}

fn junta(frase: Option<SharedString>, outra: Option<SharedString>) -> Option<SharedString> {
    match (frase, outra) {
        (Some(frase), Some(outra)) => Some(format!("{frase} {outra}").into()),
        (frase, outra) => frase.or(outra),
    }
}

impl Render for Editor {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pendurada = self
            .ao_pendurar
            .clone()
            .map(|ao_pendurar| ao_pendurar(janela, cx));
        let aberta = pendurada.as_ref().map(Option::is_some);
        let (conteudo, quantas) = pendurada
            .flatten()
            .map(|pendurada| (pendurada.conteudo, pendurada.descricao))
            .unzip();
        let descricao = junta(self.descricao.clone(), quantas);
        let editor = com_estilo(div(), text::BODY_MEDIUM)
            .id("editor")
            .role(self.papel)
            .aria_label(self.nome.clone())
            .aria_value(self.edicao.texto().to_owned())
            .aria_placeholder(self.exemplo.clone())
            .when_some(descricao, |peca, descricao| {
                peca.aria_description(descricao)
            })
            .when_some(aberta, |peca, aberta| peca.aria_expanded(aberta))
            .flex()
            .flex_1()
            .min_w_0()
            .px(px(space::S8))
            .map(|peca| match self.linhas {
                Linhas::Uma => peca.h_full().items_center(),
                Linhas::Varias => peca
                    .py(px(space::S4))
                    .track_scroll(&self.rolagem)
                    .overflow_y_scroll(),
            })
            .child(Folha {
                editor: cx.entity(),
                linhas: self.linhas,
            })
            .children(conteudo);
        if !self.uso.livre() {
            return editor.a11y_synthetic_children(|arvore| arvore.parent_node().set_disabled());
        }
        let contexto = match self.linhas {
            Linhas::Uma => CONTEXTO,
            Linhas::Varias => CONTEXTO_DE_VARIAS,
        };
        editor
            .key_context(contexto)
            .track_focus(&self.foco)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::andar))
            .on_action(cx.listener(Self::apagar))
            .on_action(cx.listener(Self::ao_escolher_tudo))
            .on_action(cx.listener(Self::copiar))
            .on_action(cx.listener(Self::recortar))
            .on_action(cx.listener(Self::colar))
            .on_action(cx.listener(Self::desfazer))
            .on_action(cx.listener(Self::refazer))
            .on_action(cx.listener(Self::confirmar))
            .when(self.linhas == Linhas::Varias, |peca| {
                peca.on_action(cx.listener(Self::andar_na_tela))
                    .on_action(cx.listener(Self::apagar_na_tela))
                    .on_action(cx.listener(Self::nova_linha))
            })
            .on_mouse_down(MouseButton::Left, cx.listener(Self::apertar))
            .on_a11y_action(AccessibleAction::SetValue, {
                let editor = cx.entity();
                move |valor, janela, cx| {
                    if let Some(ActionData::Value(texto)) = valor {
                        editor.update(cx, |editor, cx| {
                            editor.edicao.escolher_tudo();
                            editor.edicao.colar(texto);
                            editor.mudou(janela, cx);
                        });
                    }
                }
            })
    }
}

struct Folha {
    editor: Entity<Editor>,
    linhas: Linhas,
}

impl Element for Folha {
    type RequestLayoutState = ();
    type PrepaintState = Moldado;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspetor: Option<&InspectorElementId>,
        janela: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut estilo = Style::default();
        estilo.size.width = relative(1.0).into();
        if self.linhas == Linhas::Uma {
            estilo.size.height = janela.line_height().into();
            return (janela.request_layout(estilo, [], cx), ());
        }
        let (editor, letra) = (self.editor.clone(), Letra::atual(janela));
        let medir = move |conhecido: Size<Option<Pixels>>,
                          livre: Size<AvailableSpace>,
                          janela: &mut Window,
                          cx: &mut App| {
            let largura = conhecido.width.unwrap_or(match livre.width {
                AvailableSpace::Definite(largura) => largura,
                AvailableSpace::MinContent | AvailableSpace::MaxContent => Pixels::MAX,
            });
            let texto = editor.read(cx).formar(largura, &letra, janela, cx);
            size(largura, texto.tamanho().height)
        };
        estilo.flex_shrink = 0.0;
        (janela.request_measured_layout(estilo, medir), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspetor: Option<&InspectorElementId>,
        area: Bounds<Pixels>,
        _pedido: &mut (),
        janela: &mut Window,
        cx: &mut App,
    ) -> Moldado {
        let letra = Letra::atual(janela);
        let texto = self
            .editor
            .read(cx)
            .formar(area.size.width, &letra, janela, cx);
        self.editor.update(cx, |editor, cx| {
            editor.acompanhar_cursor(&texto, area, janela, cx);
            editor.desenho = Some(Desenho {
                texto: texto.clone(),
                area,
            });
        });
        texto
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspetor: Option<&InspectorElementId>,
        area: Bounds<Pixels>,
        _pedido: &mut (),
        texto: &mut Moldado,
        janela: &mut Window,
        cx: &mut App,
    ) {
        let foco = self.editor.read(cx).foco.clone();
        if foco.is_focused(janela) {
            let entrada = ElementInputHandler::new(area, self.editor.clone());
            janela.handle_input(&foco, entrada, cx);
        }
        self.seguir_mouse(janela, cx);
        janela.with_content_mask(Some(ContentMask { bounds: area }), |janela| {
            self.pintar(area, texto, &foco, janela, cx);
        });
    }
}

impl Folha {
    fn pintar(
        &self,
        area: Bounds<Pixels>,
        texto: &Moldado,
        foco: &FocusHandle,
        janela: &mut Window,
        cx: &mut App,
    ) {
        let tema = cx.tema();
        let editor = self.editor.read(cx);
        let inicio = area.origin - point(editor.recuo, Pixels::ZERO);
        let escolhida = editor.edicao.selecao();
        let cursor = if editor.edicao.texto().is_empty() {
            area.origin
        } else {
            inicio + texto.lugar_de(editor.edicao.cursor())
        };
        if !escolhida.is_empty() {
            let cor = if janela.is_window_active() {
                tema.accent
            } else {
                tema.border.subtle
            };
            for faixa in texto.faixas(&escolhida, area.size.width + editor.recuo) {
                janela.paint_quad(fill(faixa + inicio, tinta(cor)));
            }
        }
        texto.pintar(inicio, janela, cx);
        if foco.is_focused(janela) && janela.is_window_active() && escolhida.is_empty() {
            let traco = Bounds::new(
                point(cursor.x.floor(), cursor.y),
                size(px(stroke::BRAND), texto.linha()),
            );
            janela.paint_quad(fill(traco, tinta(tema.accent_text)));
        }
    }

    fn seguir_mouse(&self, janela: &mut Window, cx: &App) {
        if self.editor.read(cx).mouse == Mouse::Solto {
            return;
        }
        let editor = self.editor.clone();
        janela.on_mouse_event(move |evento: &MouseMoveEvent, fase, janela, cx| {
            if fase.bubble() && evento.pressed_button == Some(MouseButton::Left) {
                editor.update(cx, |editor, cx| {
                    editor.arrastar(evento.position, janela, cx);
                });
            }
        });
        let editor = self.editor.clone();
        janela.on_mouse_event(move |_: &MouseUpEvent, fase, _, cx| {
            if fase.bubble() {
                editor.update(cx, |editor, cx| {
                    editor.mouse = Mouse::Solto;
                    cx.notify();
                });
            }
        });
    }
}

#[cfg(test)]
mod testes {
    use gpui::{TestAppContext, VisualTestContext};
    use rookery_tokens::{Brand, ColorMode};

    use super::*;

    fn em_foco(cx: &mut TestAppContext) -> (Entity<Editor>, &mut VisualTestContext) {
        cx.update(|cx| {
            crate::iniciar(cx, Brand::NEUTRAL, ColorMode::Light).expect("as fontes vêm no pacote");
        });
        cx.add_window_view(|janela, cx| {
            let editor = Editor::novo("Nome".into(), Role::TextInput, cx);
            editor.foco.focus(janela, cx);
            editor
        })
    }

    #[gpui::test]
    fn til_e_letra_viram_uma_letra_so_e_um_passo_de_desfazer(cx: &mut TestAppContext) {
        let (editor, cx) = em_foco(cx);
        cx.simulate_input("p");
        editor.update_in(cx, |editor, janela, cx| {
            editor.replace_and_mark_text_in_range(None, "~", Some(1..1), janela, cx);
            assert_eq!(editor.texto(), "p~");
            assert_eq!(editor.marked_text_range(janela, cx), Some(1..2));
            editor.replace_text_in_range(None, "ã", janela, cx);
            assert_eq!(editor.marked_text_range(janela, cx), None);
        });
        cx.simulate_input("o");
        editor.read_with(cx, |editor, _| assert_eq!(editor.texto(), "pão"));
        cx.simulate_keystrokes("cmd-z");
        editor.read_with(cx, |editor, _| assert!(!editor.texto().contains('~')));
    }

    #[gpui::test]
    fn composicao_desistida_nao_deixa_rastro(cx: &mut TestAppContext) {
        let (editor, cx) = em_foco(cx);
        editor.update_in(cx, |editor, janela, cx| {
            editor.replace_and_mark_text_in_range(None, "に", Some(1..1), janela, cx);
            editor.replace_and_mark_text_in_range(None, "にほ", Some(2..2), janela, cx);
            assert_eq!(editor.texto(), "にほ");
            editor.replace_and_mark_text_in_range(None, "", Some(0..0), janela, cx);
            assert_eq!(editor.texto(), "");
            assert_eq!(editor.marked_text_range(janela, cx), None);
        });
    }

    #[gpui::test]
    fn janela_de_sugestoes_abre_embaixo_do_que_esta_sendo_composto(cx: &mut TestAppContext) {
        let (editor, cx) = em_foco(cx);
        cx.simulate_input("ab");
        editor.update_in(cx, |editor, janela, cx| {
            let area = editor.desenho.as_ref().map(|desenho| desenho.area);
            let area = area.expect("a linha já foi desenhada");
            let letra = editor
                .bounds_for_range(1..2, area, janela, cx)
                .expect("a letra tem lugar");
            assert!(letra.left() > area.left());
            assert!(letra.size.width > Pixels::ZERO);
            let achada = editor.character_index_for_point(letra.origin, janela, cx);
            assert_eq!(achada, Some(1));
        });
    }

    #[gpui::test]
    fn texto_longo_rola_para_o_cursor_ficar_a_vista(cx: &mut TestAppContext) {
        let (editor, cx) = em_foco(cx);
        cx.simulate_resize(size(px(100.0), px(40.0)));
        cx.simulate_input("abcdefghijklmnopqrstuvwxyz");
        cx.run_until_parked();
        editor.read_with(cx, |editor, _| assert!(editor.recuo > px(80.0)));
        cx.simulate_keystrokes("cmd-left");
        editor.read_with(cx, |editor, _| assert_eq!(editor.recuo, Pixels::ZERO));
    }
}
