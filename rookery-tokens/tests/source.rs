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
    for (mode, name) in [(ColorMode::Light, "light"), (ColorMode::Dark, "dark")] {
        let theme = Theme::new(&Brand::NEUTRAL, mode);
        for (actual, path) in [
            (theme.background.panel, "background/panel"),
            (theme.background.inset, "background/inset"),
            (theme.background.control, "background/control"),
            (theme.background.control_hover, "background/control-hover"),
            (theme.background.floating, "background/floating"),
            (theme.background.inverse, "background/inverse"),
            (theme.background.veil, "background/veil"),
            (theme.text.strong, "text/strong"),
            (theme.text.medium, "text/medium"),
            (theme.text.weak, "text/weak"),
            (theme.text.inverse, "text/inverse"),
            (theme.border.subtle, "border/subtle"),
            (theme.border.strong, "border/strong"),
            (theme.border.swatch, "border/swatch"),
            (theme.badge.background, "badge/background"),
            (theme.badge.text, "badge/text"),
            (theme.signal.error, "signal/error"),
            (theme.signal.ok, "signal/ok"),
        ] {
            assert_eq!(
                actual,
                color(&source, &format!("theme/{name}/{path}")),
                "{name}/{path}"
            );
        }
    }
}

#[test]
fn sizes_match_the_source() {
    let source = source();
    for (actual, path) in [
        (radius::CELL, "radius/cell"),
        (radius::CONTROL, "radius/control"),
        (radius::FLOATING, "radius/floating"),
        (radius::PANEL, "radius/panel"),
        (radius::WINDOW, "radius/window"),
        (space::S2, "space/2"),
        (space::S32, "space/32"),
        (height::CHIP, "height/chip"),
        (height::CONTROL, "height/control"),
        (height::CONTROL_LARGE, "height/control-large"),
        (height::ICON, "height/icon"),
        (cell::MOTION, "cell/motion"),
        (cell::ICON, "cell/icon"),
    ] {
        assert_eq!(f64::from(actual), number(&source, path), "{path}");
    }
}

#[test]
fn durations_match_the_source() {
    let source = source();
    for (actual, path) in [
        (duration::BEAT, "duration/beat"),
        (duration::TEXT, "duration/text"),
        (duration::RESPONSE, "duration/response"),
        (duration::SLIDE, "duration/slide"),
        (duration::SWAP, "duration/swap"),
        (duration::NOTICE, "duration/notice"),
        (duration::CONTENT, "duration/content"),
        (duration::CROSSING, "duration/crossing"),
        (duration::BRAND, "duration/brand"),
        (duration::WAIT, "duration/wait"),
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
        (curve::EASE_OUT, "ease-out"),
        (curve::EASE_IN, "ease-in"),
        (curve::SPRING, "spring"),
        (curve::SPRING_SHORT, "spring-short"),
    ] {
        let written: Vec<f32> = source["curve"][name]["$value"]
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
        (front::SMALL, "small"),
        (front::MEDIUM, "medium"),
        (front::WINDOW, "window"),
    ] {
        let written = source["front"][name]["$value"].as_f64();
        assert_eq!(Some(f64::from(actual)), written, "{name}");
    }
}

#[test]
fn text_sizes_match_the_source() {
    let source = source();
    for (style, name) in [
        (text::BRAND_LARGE, "brand-large"),
        (text::BRAND_MEDIUM, "brand-medium"),
        (text::BRAND_SMALL, "brand-small"),
        (text::TITLE_LARGE, "title-large"),
        (text::TITLE_MEDIUM, "title-medium"),
        (text::TITLE_SMALL, "title-small"),
        (text::BODY_LARGE, "body-large"),
        (text::BODY_MEDIUM, "body-medium"),
        (text::LABEL_MEDIUM, "label-medium"),
        (text::LABEL_SMALL, "label-small"),
    ] {
        let value = &source["type"][name]["$value"];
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
fn more_contrast_makes_the_faintest_text_and_borders_stand_out() {
    for mode in [ColorMode::Light, ColorMode::Dark] {
        let normal = Theme::new(&Brand::NEUTRAL, mode);
        let theme = normal.with_more_contrast();
        let backgrounds = [
            theme.background.panel,
            theme.background.inset,
            theme.background.floating,
            theme.background.control,
            theme.background.control_hover,
        ];
        for background in backgrounds {
            let contrast = theme.text.weak.contrast(background);
            assert!(contrast >= 4.5, "text on {background:?} in {mode:?}");
            assert!(contrast > normal.text.weak.contrast(background));
        }
        let (border, panel) = (theme.border.subtle, theme.background.panel);
        assert!(border.contrast(panel) >= 3.0, "border in {mode:?}");
        assert_eq!(theme.border.panel, Some(border));
        assert_eq!(normal.border.panel, None);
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
