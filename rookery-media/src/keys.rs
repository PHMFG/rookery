use std::time::Duration;

use gpui::{ClickEvent, Context, KeyDownEvent, KeyboardButton, Keystroke};
use rookery_macos::Precision;

use crate::Player;

pub(crate) const SHORTCUTS: &str = "Space J K L";
const JUMP: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    Toggle,
    Back,
    Forward,
}

impl Command {
    fn from_key(keys: &Keystroke) -> Option<Self> {
        if keys.modifiers.modified() {
            return None;
        }
        match keys.key.as_str() {
            "space" | "k" => Some(Self::Toggle),
            "j" => Some(Self::Back),
            "l" => Some(Self::Forward),
            _ => None,
        }
    }
}

pub(crate) fn press(player: &mut Player, event: &KeyDownEvent, cx: &mut Context<Player>) {
    let Some(command) = Command::from_key(&event.keystroke) else {
        return;
    };
    match command {
        Command::Toggle if event.is_held => {}
        Command::Toggle => player.toggle(cx),
        Command::Back => {
            let to = player.position().saturating_sub(JUMP);
            player.seek(to, Precision::Exact, cx);
        }
        Command::Forward => {
            let to = player.position().saturating_add(JUMP);
            player.seek(to, Precision::Exact, cx);
        }
    }
    cx.stop_propagation();
}

pub(crate) fn press_letter(player: &mut Player, event: &KeyDownEvent, cx: &mut Context<Player>) {
    if event.keystroke.key != "space" {
        press(player, event, cx);
    }
}

pub(crate) fn is_from_space(click: &ClickEvent) -> bool {
    matches!(click, ClickEvent::Keyboard(click) if click.button == KeyboardButton::Space)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(keys: &'static str) -> Option<Command> {
        Command::from_key(&Keystroke::parse(keys).unwrap())
    }

    #[test]
    fn arrows_and_shortcuts_with_command_stay_with_the_app() {
        assert_eq!(command("space"), Some(Command::Toggle));
        assert_eq!(command("j"), Some(Command::Back));
        assert_eq!(command("l"), Some(Command::Forward));
        for other in ["left", "right", "cmd-l", "cmd-k", "escape"] {
            assert_eq!(command(other), None, "{other}");
        }
    }
}
