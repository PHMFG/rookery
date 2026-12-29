use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSWorkspace};
use objc2_foundation::{NSArray, NSString};

const LIGHT: &str = "NSAppearanceNameAqua";
const DARK: &str = "NSAppearanceNameDarkAqua";

pub(crate) fn reduces_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

pub(crate) fn increases_contrast() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast()
}

pub(crate) fn is_dark() -> bool {
    let Some(main_thread) = MainThreadMarker::new() else {
        return false;
    };
    let appearance = NSApplication::sharedApplication(main_thread).effectiveAppearance();
    let names = NSArray::from_retained_slice(&[LIGHT, DARK].map(NSString::from_str));
    appearance
        .bestMatchFromAppearancesWithNames(&names)
        .is_some_and(|name| name.to_string() == DARK)
}
