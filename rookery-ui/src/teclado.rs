use gpui::{App, KeyBinding, Window, actions};

actions!(peca, [Avancar, Voltar, Fechar, Confirmar]);

pub(crate) fn ligar(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", Avancar, None),
        KeyBinding::new("shift-tab", Voltar, None),
        KeyBinding::new("escape", Fechar, None),
    ]);
    cx.on_action(|_: &Avancar, cx| na_janela_ativa(cx, Window::focus_next));
    cx.on_action(|_: &Voltar, cx| na_janela_ativa(cx, Window::focus_prev));
}

fn na_janela_ativa(cx: &mut App, passo: fn(&mut Window, &mut App)) {
    cx.defer(move |cx| {
        if let Some(janela) = cx.active_window() {
            let _janela_fechou = janela.update(cx, |_, janela, cx| passo(janela, cx));
        }
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sentido {
    Anterior,
    Seguinte,
}

pub(crate) fn vizinho(
    atual: Option<usize>,
    sentido: Sentido,
    total: usize,
    escolhivel: impl Fn(usize) -> bool,
) -> Option<usize> {
    let passos = 1..=total;
    match sentido {
        Sentido::Seguinte => {
            let inicio = atual.unwrap_or(total.saturating_sub(1));
            passos
                .map(|passo| (inicio + passo) % total)
                .find(|indice| escolhivel(*indice))
        }
        Sentido::Anterior => {
            let inicio = atual.unwrap_or(0);
            passos
                .map(|passo| (inicio + total - passo) % total)
                .find(|indice| escolhivel(*indice))
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn seta_pula_o_que_nao_pode_ser_escolhido_e_da_a_volta() {
        let escolhivel = |indice| indice != 1;
        assert_eq!(vizinho(None, Sentido::Seguinte, 3, escolhivel), Some(0));
        assert_eq!(vizinho(Some(0), Sentido::Seguinte, 3, escolhivel), Some(2));
        assert_eq!(vizinho(Some(2), Sentido::Seguinte, 3, escolhivel), Some(0));
        assert_eq!(vizinho(None, Sentido::Anterior, 3, escolhivel), Some(2));
        assert_eq!(vizinho(Some(2), Sentido::Anterior, 3, escolhivel), Some(0));
    }

    #[test]
    fn lista_sem_nada_para_escolher_nao_tem_vizinho() {
        assert_eq!(vizinho(None, Sentido::Seguinte, 0, |_| true), None);
        assert_eq!(vizinho(Some(1), Sentido::Anterior, 3, |_| false), None);
    }
}
