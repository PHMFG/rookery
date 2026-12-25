use rookery_tokens::{
    Brand, Color, ColorMode, Theme, cell, curve, duration, front, height, radius, space, text,
};
use serde_json::Value;

fn source() -> Value {
    serde_json::from_str(include_str!("../../docs/tokens.json")).expect("tokens.json is valid")
}

fn color(source: &Value, path: &str) -> Color {
    let value = source.pointer(&format!("/{path}/$value")).expect(path);
    if let Some(reference) = value.as_str() {
        let target = reference.trim_matches(['{', '}']).replace('.', "/");
        return color(source, &target);
    }
    let hex = value["hex"].as_str().expect("color has hex");
    let base = Color::hex(u32::from_str_radix(&hex[1..], 16).expect("valid hex"));
    match value["alpha"].as_f64() {
        Some(alpha) => base.with_opacity((alpha * 100.0).round() as u8),
        None => base,
    }
}

fn number(source: &Value, path: &str) -> f64 {
    source
        .pointer(&format!("/{path}/$value/value"))
        .and_then(Value::as_f64)
        .expect(path)
}

#[test]
fn colors_of_both_modes_match_the_source() {
    let source = source();
    for (mode, name) in [(ColorMode::Light, "claro"), (ColorMode::Dark, "escuro")] {
        let theme = Theme::new(&Brand::NEUTRAL, mode);
        for (actual, path) in [
            (theme.background.panel, "fundo/painel"),
            (theme.background.inset, "fundo/recuo"),
            (theme.background.control, "fundo/controle"),
            (theme.background.control_hover, "fundo/controle-hover"),
            (theme.background.floating, "fundo/flutuante"),
            (theme.background.inverse, "fundo/inverso"),
            (theme.background.veil, "fundo/veu"),
            (theme.text.strong, "texto/forte"),
            (theme.text.medium, "texto/medio"),
            (theme.text.weak, "texto/fraco"),
            (theme.text.inverse, "texto/inverso"),
            (theme.border.subtle, "borda/sutil"),
            (theme.border.strong, "borda/forte"),
            (theme.border.swatch, "borda/amostra"),
            (theme.badge.background, "selo/fundo"),
            (theme.badge.text, "selo/texto"),
            (theme.signal.error, "sinal/erro"),
            (theme.signal.ok, "sinal/ok"),
        ] {
            assert_eq!(
                actual,
                color(&source, &format!("tema/{name}/{path}")),
                "{name}/{path}"
            );
        }
    }
}

#[test]
fn sizes_match_the_source() {
    let source = source();
    for (actual, path) in [
        (radius::CELL, "raio/celula"),
        (radius::CONTROL, "raio/controle"),
        (radius::FLOATING, "raio/flutuante"),
        (radius::PANEL, "raio/painel"),
        (radius::WINDOW, "raio/janela"),
        (space::S2, "espaco/2"),
        (space::S32, "espaco/32"),
        (height::CHIP, "altura/chip"),
        (height::CONTROL, "altura/controle"),
        (height::CONTROL_LARGE, "altura/controle-g"),
        (height::ICON, "altura/icone"),
        (cell::MOTION, "celula/movimento"),
        (cell::ICON, "celula/icone"),
    ] {
        assert_eq!(f64::from(actual), number(&source, path), "{path}");
    }
}

#[test]
fn durations_match_the_source() {
    let source = source();
    for (actual, path) in [
        (duration::BEAT, "tempo/batida"),
        (duration::TEXT, "tempo/texto"),
        (duration::RESPONSE, "tempo/resposta"),
        (duration::SLIDE, "tempo/deslize"),
        (duration::SWAP, "tempo/troca"),
        (duration::NOTICE, "tempo/aviso"),
        (duration::CONTENT, "tempo/conteudo"),
        (duration::CROSSING, "tempo/travessia"),
        (duration::BRAND, "tempo/marca"),
        (duration::WAIT, "tempo/espera"),
    ] {
        let milliseconds = actual.as_secs_f64() * 1000.0;
        assert!(
            (milliseconds - number(&source, path)).abs() < 0.01,
            "{path}"
        );
    }
}

#[test]
fn curves_match_the_source() {
    let source = source();
    for (actual, name) in [
        (curve::S, "s"),
        (curve::EASE_OUT, "freada"),
        (curve::EASE_IN, "arrancada"),
        (curve::SPRING, "mola"),
        (curve::SPRING_SHORT, "mola-curta"),
    ] {
        let written: Vec<f32> = source["curva"][name]["$value"]
            .as_array()
            .expect(name)
            .iter()
            .filter_map(|point| point.as_f64().map(|point| point as f32))
            .collect();
        assert_eq!(
            [actual.x1, actual.y1, actual.x2, actual.y2],
            written.as_slice(),
            "{name}"
        );
    }
}

#[test]
fn fronts_match_the_source() {
    let source = source();
    for (actual, name) in [
        (front::SMALL, "pequena"),
        (front::MEDIUM, "media"),
        (front::WINDOW, "janela"),
    ] {
        let written = source["frente"][name]["$value"].as_f64();
        assert_eq!(Some(f64::from(actual)), written, "{name}");
    }
}

#[test]
fn text_sizes_match_the_source() {
    let source = source();
    for (style, name) in [
        (text::BRAND_LARGE, "marca-grande"),
        (text::BRAND_MEDIUM, "marca-media"),
        (text::BRAND_SMALL, "marca-pequena"),
        (text::TITLE_LARGE, "titulo-g"),
        (text::TITLE_MEDIUM, "titulo-m"),
        (text::TITLE_SMALL, "titulo-p"),
        (text::BODY_LARGE, "corpo-g"),
        (text::BODY_MEDIUM, "corpo-m"),
        (text::LABEL_MEDIUM, "rotulo-m"),
        (text::LABEL_SMALL, "rotulo-p"),
    ] {
        let value = &source["tipo"][name]["$value"];
        assert_eq!(
            value["fontSize"]["value"].as_f64(),
            Some(f64::from(style.size)),
            "{name}"
        );
        assert_eq!(
            value["fontWeight"].as_u64(),
            Some(u64::from(style.weight)),
            "{name}"
        );
    }
}

#[test]
fn text_on_background_exceeds_4_5_contrast_in_both_modes() {
    for mode in [ColorMode::Light, ColorMode::Dark] {
        let theme = Theme::new(&Brand::NEUTRAL, mode);
        for background in [
            theme.background.panel,
            theme.background.inset,
            theme.background.control,
        ] {
            for text in [theme.text.strong, theme.text.medium, theme.text.weak] {
                assert!(
                    text.contrast(background) >= 4.5,
                    "{mode:?} {text:?} on {background:?}"
                );
            }
        }
    }
}

#[test]
fn accent_stands_out_against_the_panel_in_both_modes() {
    for mode in [ColorMode::Light, ColorMode::Dark] {
        let theme = Theme::new(&Brand::NEUTRAL, mode);
        assert!(
            theme.accent.contrast(theme.background.panel) >= 3.0,
            "the accent disappears into the panel in {mode:?} mode"
        );
        for background in [theme.accent, theme.accent_hover] {
            assert!(
                theme.on_accent.contrast(background) >= 4.5,
                "text on the accent color cannot be read in {mode:?} mode"
            );
        }
    }
}
