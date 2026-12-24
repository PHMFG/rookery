use std::time::Duration;

use gpui::{BoxShadow, px};
use rookery_tokens::{Color, height, space};

use crate::appearance::tinta;

pub(crate) const ANEL: f32 = 2.0;
pub(crate) const FOLGA_DO_ANEL: f32 = 2.0;
pub(crate) const DESATIVADO: f32 = 0.4;

pub(crate) const ALVO_MINIMO: f32 = 24.0;
pub(crate) const FAIXA: f32 = 44.0;
pub(crate) const ALTURA_DA_PROPRIEDADE: f32 = 24.0;
pub(crate) const ALTURA_DO_AJUSTE: f32 = 50.0;
pub(crate) const ALTURA_DA_LEGENDA: f32 = 16.0;
pub(crate) const CABECALHO_DA_LISTA: f32 = height::CONTROL;
pub(crate) const NOME_NA_LISTA: f32 = 160.0;
pub(crate) const RECUO_DO_SEGUNDO_NIVEL: f32 = 20.0;
pub(crate) const RECUO_DO_CANTO: f32 = space::S4;

pub(crate) const FLUTUANTE_MINIMA: f32 = 180.0;
pub(crate) const FLUTUANTE_MAXIMA: f32 = 320.0;
pub(crate) const BUSCA_MINIMA: f32 = 240.0;
pub(crate) const BUSCA_MAXIMA: f32 = 480.0;
pub(crate) const DIALOGO: f32 = 440.0;
pub(crate) const BARRA: f32 = 184.0;
pub(crate) const INSPETOR: f32 = 240.0;
pub(crate) const ALTURA_DA_PLACA: f32 = 80.0;
pub(crate) const ICONE_DO_VAZIO: f32 = 40.0;
pub(crate) const ICONE_PEQUENO: f32 = 16.0;

pub(crate) const ESPERA_DA_DICA: Duration = Duration::from_millis(500);
pub(crate) const ESPERA_DA_BUSCA: Duration = Duration::from_millis(300);
pub(crate) const COPIADO: Duration = Duration::from_secs(2);
pub(crate) const AVISO_COM_DESFAZER: Duration = Duration::from_secs(10);
pub(crate) const AVISO_SIMPLES: Duration = Duration::from_secs(5);

const PRETO: Color = Color::hex(0x000000);

pub(crate) fn flutua() -> Vec<BoxShadow> {
    vec![
        sombra(2.0, 4.0, 0.0, PRETO.with_opacity(8)),
        sombra(16.0, 40.0, -8.0, PRETO.with_opacity(18)),
    ]
}

fn sombra(descida: f32, desfoque: f32, expansao: f32, cor: Color) -> BoxShadow {
    BoxShadow::new(px(0.0), px(descida), tinta(cor))
        .blur_radius(px(desfoque))
        .spread_radius(px(expansao))
}
