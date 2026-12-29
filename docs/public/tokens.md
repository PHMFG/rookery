Colors, radii, spacing, timing, and text styles of the by ph family.

Rookery comes with only the neutral colors. The color of each app comes in through a `Brand`:

```
use rookery_tokens::{Brand, ColorMode, Theme};

let theme = Theme::new(&Brand::NEUTRAL, ColorMode::Light);
assert!(theme.text.strong.contrast(theme.background.panel) > 4.5);
```

`Theme::with_more_contrast` gives the same theme with the weak text and the thin borders easier to see, for whoever turned on "Increase contrast" in macOS. An app that uses `rookery-ui` doesn't call it: the window follows the setting by itself.

The values come from `docs/tokens.json`, and a test fails on any difference.

Each app builds its own `Brand`. The accent is given twice, `accent_light` and `accent_dark`, so that it never disappears on the panel. An app with a single color repeats it.

`Color` is made from a color code in the design book, with `hex`. `with_opacity` is for veils and states, `rgba` returns the number the screen expects, and `contrast` measures how readable a text is on a background:

```
use rookery_tokens::Color;

let blue = Color::hex(0x3366ff);
assert_eq!(blue.with_opacity(50).rgba(), 0x3366_ff80);
assert!(blue.contrast(Color::hex(0xffffff)) > 4.5);
```

# Motion

`duration` has the durations, `curve` has the five curves, and `front` says how many cells the band where two colors mix has: 4 on a small component, 8 on a button and a panel, 16 on the whole window. A `duration::BEAT` lasts 1/30 of a second, and a moving cell is `cell::MOTION` on a side. `rookery-ui` does the math.
