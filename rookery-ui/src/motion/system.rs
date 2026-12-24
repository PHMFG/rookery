use objc2_app_kit::NSWorkspace;

pub(crate) fn reduz_movimento() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}
