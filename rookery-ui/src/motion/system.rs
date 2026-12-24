use objc2_app_kit::NSWorkspace;

pub(crate) fn reduces_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}
