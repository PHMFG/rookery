use objc2::MainThreadMarker;
use objc2_app_kit::{NSAppearance, NSApplication, NSWorkspace};
use objc2_foundation::{NSArray, NSString};

const LIGHT: [&str; 2] = ["NSAppearanceNameAqua", "NSAppearanceNameAccessibilityAqua"];
const DARK: [&str; 2] = [
    "NSAppearanceNameDarkAqua",
    "NSAppearanceNameAccessibilityDarkAqua",
];

pub(crate) fn reduces_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

pub(crate) fn increases_contrast() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast()
}

pub(crate) fn is_dark() -> bool {
    MainThreadMarker::new().is_some_and(|main_thread| {
        is_dark_appearance(&NSApplication::sharedApplication(main_thread).effectiveAppearance())
    })
}

fn is_dark_appearance(appearance: &NSAppearance) -> bool {
    let names: Vec<_> = LIGHT
        .into_iter()
        .chain(DARK)
        .map(NSString::from_str)
        .collect();
    appearance
        .bestMatchFromAppearancesWithNames(&NSArray::from_retained_slice(&names))
        .is_some_and(|name| is_dark_name(&name.to_string()))
}

fn is_dark_name(name: &str) -> bool {
    DARK.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dark_names_are_dark_with_more_contrast_too() {
        for (name, dark) in [
            ("NSAppearanceNameAqua", false),
            ("NSAppearanceNameAccessibilityAqua", false),
            ("NSAppearanceNameDarkAqua", true),
            ("NSAppearanceNameAccessibilityDarkAqua", true),
        ] {
            assert_eq!(is_dark_name(name), dark, "{name}");
        }
    }

    #[test]
    fn macos_finds_the_mode_of_every_appearance_it_has() {
        for (name, dark) in [
            ("NSAppearanceNameAqua", false),
            ("NSAppearanceNameVibrantLight", false),
            ("NSAppearanceNameAccessibilityAqua", false),
            ("NSAppearanceNameAccessibilityVibrantLight", false),
            ("NSAppearanceNameDarkAqua", true),
            ("NSAppearanceNameVibrantDark", true),
            ("NSAppearanceNameAccessibilityDarkAqua", true),
            ("NSAppearanceNameAccessibilityVibrantDark", true),
        ] {
            let appearance = NSAppearance::appearanceNamed(&NSString::from_str(name))
                .unwrap_or_else(|| panic!("macOS has {name}"));
            assert_eq!(is_dark_appearance(&appearance), dark, "{name}");
        }
    }
}
