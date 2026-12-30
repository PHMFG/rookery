---
version: alpha
name: byph system
description: Interface for Magpie, Starling, Weaver and Finch on the Mac. Values for Magpie mode, light theme. The other modes are in tokens.json and in the Colors chapter.
colors:
  primary: "#005DFF"
  primary-hover: "#004AD1"
  on-primary: "#FFFFFF"
  accent-text: "#005DFF"
  accent-soft: "#EBF1FF"
  surface: "#FFFFFF"
  surface-inset: "#F5F5F5"
  surface-control: "#EFEFEF"
  surface-control-hover: "#E4E4E4"
  surface-inverse: "#131313"
  on-surface: "#131313"
  on-surface-medium: "#545454"
  on-surface-weak: "#696969"
  on-surface-inverse: "#FFFFFF"
  border-subtle: "#E4E4E4"
  border-strong: "#8A8A8A"
  error: "#C8102E"
  success: "#1A7A25"
  starling: "#8528FF"
  weaver: "#FFC100"
  finch: "#FF3D00"
  reserved-green: "#39C946"
typography:
  brand-large:
    fontFamily: Sora
    fontSize: 128px
    fontWeight: 400
    lineHeight: 1.0
    letterSpacing: -0.08em
  brand-medium:
    fontFamily: Sora
    fontSize: 48px
    fontWeight: 400
    lineHeight: 1.05
    letterSpacing: -0.08em
  brand-small:
    fontFamily: Sora
    fontSize: 18px
    fontWeight: 400
    lineHeight: 1.1
    letterSpacing: -0.08em
  title-large:
    fontFamily: Sora
    fontSize: 32px
    fontWeight: 400
    lineHeight: 1.2
    letterSpacing: -0.05em
  title-medium:
    fontFamily: Sora
    fontSize: 20px
    fontWeight: 400
    lineHeight: 1.3
    letterSpacing: -0.04em
  title-small:
    fontFamily: Sora
    fontSize: 15px
    fontWeight: 600
    lineHeight: 1.333
    letterSpacing: -0.02em
  body-large:
    fontFamily: Sora
    fontSize: 15px
    fontWeight: 400
    lineHeight: 1.6
    letterSpacing: -0.01em
  body-medium:
    fontFamily: Sora
    fontSize: 13px
    fontWeight: 400
    lineHeight: 1.385
    letterSpacing: -0.01em
  label-medium:
    fontFamily: Sora
    fontSize: 13px
    fontWeight: 600
    lineHeight: 1.385
    letterSpacing: -0.01em
  label-small:
    fontFamily: Sora
    fontSize: 12px
    fontWeight: 400
    lineHeight: 1.333
    letterSpacing: 0em
rounded:
  cell: 4px
  control: 8px
  floating: 12px
  panel: 16px
  window: 24px
spacing:
  s2: 2px
  s4: 4px
  s8: 8px
  s12: 12px
  s16: 16px
  s24: 24px
  s32: 32px
components:
  window:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    rounded: "{rounded.window}"
    padding: 8px
  panel:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.on-surface}"
    rounded: "{rounded.panel}"
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    typography: "{typography.label-medium}"
    rounded: "{rounded.control}"
    height: 28px
  button-primary-hover:
    backgroundColor: "{colors.primary-hover}"
    textColor: "{colors.on-primary}"
  button-secondary:
    backgroundColor: "{colors.surface-control}"
    textColor: "{colors.on-surface}"
    typography: "{typography.label-medium}"
    rounded: "{rounded.control}"
    height: 28px
  button-secondary-hover:
    backgroundColor: "{colors.surface-control-hover}"
    textColor: "{colors.on-surface}"
  text-field:
    backgroundColor: "{colors.surface-control}"
    textColor: "{colors.on-surface-weak}"
    typography: "{typography.body-medium}"
    rounded: "{rounded.control}"
    height: 28px
  text-field-hover:
    backgroundColor: "{colors.surface-control-hover}"
    textColor: "{colors.on-surface-medium}"
  tag-chip-removable:
    backgroundColor: "{colors.accent-soft}"
    textColor: "{colors.accent-text}"
    typography: "{typography.label-small}"
    rounded: "{rounded.cell}"
    height: 20px
  tooltip:
    backgroundColor: "{colors.surface-inverse}"
    textColor: "{colors.on-surface-inverse}"
    typography: "{typography.label-small}"
    rounded: "{rounded.control}"
    height: 28px
---

# byph interface rulebook

This book says how to build the interface of Magpie, Starling, Weaver and Finch. It was written so that an AI agent can build a screen without seeing the Figma file. Version 1, December 22, 2026.

## How to use this book

1. Read "Laws" and "Overview" in full. Then read only the chapters for the component you are going to make.
2. Take the values from `tokens.json`. Never copy a number or a color into the screen's code.
3. Look for the component in "Components". If it exists, use it. If it does not, follow "When a component is missing".
4. Before you deliver, go through the "Checklist" at the end.

**Strength of words.** "Must" and "must not" are mandatory. "Prefer" allows an exception, written in the code with the reason.

**Who wins when there is a conflict.** A new request from ph; then this book; then `tokens.json`; then Figma; last, the macOS conventions. If two of them contradict each other, stop and ask.

**What has been decided.** `[ph]` marks what ph decided. `[proposal]` marks what Claude proposed and ph has not approved yet. Build the proposals as they are, but keep them isolated in tokens or in a single component, because they may change. A rule with no mark follows from a cited standard or from the measurements of the components.

| Topic | Status |
|---|---|
| Names and roles of the four apps | [ph] |
| Magpie blue, Starling purple, Weaver yellow | [ph] |
| Finch orange, #FF3D00 | [proposal], color held in reserve |
| Sora, with the brand in lowercase and tight letters | [ph] |
| Round corners with dither; flat colors; no gradient | [ph] |
| The same components in all four apps | [ph] |
| Pixel icons, version 1, 9 × 9 | [ph] |
| In light, the whole window in the app color | [ph], approved on December 22 |
| The frame as the Magpie application icon and the weave as the Weaver icon; they are not the logo | [ph] |
| In dark, the app color on the brand plate, frame and sidebar in a gray tinted toward it, panel in neutral gray | [ph], approved on December 22 in Magpie and Weaver |
| Radius scale 24, 16, 12, 8, 4 | [proposal] |
| Animations in the "Motion" chapter | [ph], approved on December 22 |
| Everything in Rust, under 100 MB per app | [ph] |

## Laws

These ten rules apply to every screen, with no exception.

1. **Flat color.** Every fill is a single color. There must be no gradient, glow, glass or blur. [ph]
2. **A change of color is dither.** When one color has to become another, it does so in square cells, each in one of the two colors. There must be no color in between and no half-transparent cell. [ph]
3. **Round corner outside, straight cell inside.** The container is round. The cell is square. [ph]
4. **Only five radii:** 24, 16, 12, 8 and 4. The focus ring is the exception: it follows the component, 4 outward.
5. **One window, one app color.** Another app's color appears only on its glyph, on the button that leads to it or in Finch.
6. **The content is the most colorful thing in the panel.** The panel is neutral so that it does not compete with the person's photos and text.
7. **Only what is on top floats.** Shadow exists on menus, notices, dialogs and the extension window. Buttons, cards and panels have no shadow.
8. **One primary button per panel.**
9. **The response comes before the motion.** The click counts in the first frame. Animation is a consequence and never delays the next action.
10. **Nothing depends on color alone.** An error has text. An active item changes background and weight. A selected item has a ring and a glyph.

## Overview

Four local tools for a person who creates, with bird names. The look is modern and a little futuristic, with the precision of a machine made of small squares. It is compact, because the person wants to see many things at once.

| App | What it does | Color | 5 × 5 glyph |
|---|---|---|---|
| **magpie** | keeps and finds references; has search by meaning | blue | frame with a dot |
| **starling** | generates images with local models, in the .plume format | purple | star |
| **weaver** | local notes, as lines, blocks or grid | yellow | weave |
| **finch** | assistant that uses the other three | orange and the family arc | diamond |

Glyph drawings, where `#` is a filled cell:

```
magpie   starling  weaver   finch
#####    #.#.#     .#.#.    ..#..
#...#    .###.     #####    .###.
#.#.#    #####     .#.#.    #####
#...#    .###.     #####    .###.
#####    #.#.#     .#.#.    ..#..
```

**Switching apps is switching the mode.** The screen is the same; the color, the name and the glyph change. There must not be a "Magpie" component with a different radius or height.

## Colors

Colors come in three layers: `base` holds the values; `app` picks the color family; `theme` picks light or dark. The screen uses only names from `app` and `theme`, never from `base`. The exceptions are the Finch arc and another app's glyph.

### App color

| Token | magpie | starling | weaver | finch |
|---|---|---|---|---|
| `app/accent` | #005DFF | #8528FF | #FFC100 | #FF3D00 |
| `app/accent-hover` | #004AD1 | #6B12E0 | #EBAF00 | #F03900 |
| `app/on-accent` | #FFFFFF | #FFFFFF | #0A0A0A | #0A0A0A |
| `app/on-accent-medium` | #FFFFFF at 90% | #FFFFFF at 90% | #0A0A0A at 80% | #0A0A0A at 90% |
| `app/on-accent-hover` | #FFFFFF at 14% | #FFFFFF at 14% | #0A0A0A at 10% | #0A0A0A at 10% |
| `app/text-light` | #005DFF | #8528FF | #7A5800 | #C22E00 |
| `app/text-dark` | #7DA9FF | #BE92FF | #FFC100 | #FF8A66 |
| `app/soft-light` | #EBF1FF | #F0E6FF | #FFF1C2 | #FFE8E0 |
| `app/soft-dark` | #0B2354 | #2F1257 | #3D2E00 | #4A1502 |

### Theme color

| Token | Light | Dark | Use |
|---|---|---|---|
| `background/panel` | #FFFFFF | #1A1A1A | panel |
| `background/inset` | #F5F5F5 | #222222 | block inside the panel |
| `background/control` | #EFEFEF | #2C2C2C | secondary button, text field, tag |
| `background/control-hover` | #E4E4E4 | #393939 | the same, under the pointer |
| `background/floating` | #FFFFFF | #222222 | menu, notice, dialog |
| `background/inverse` | #131313 | #FFFFFF | tooltip |
| `text/strong` | #131313 | #FFFFFF | title, value, label |
| `text/medium` | #545454 | #BDBDBD | explanation, text on hover |
| `text/weak` | #696969 | #9A9A9A | count, format, text field placeholder |
| `text/inverse` | #FFFFFF | #131313 | text on `background/inverse` |
| `border/subtle` | #E4E4E4 | #333333 | divider, outline of floating surfaces |
| `border/strong` | #8A8A8A | #8A8A8A | empty box, track of a switch that is off |
| `border/swatch` | #131313 | #8A8A8A | outline of a nearly black color swatch |
| `badge/background` | #131313 | #131313 | badge on a photo |
| `badge/text` | #FFFFFF | #FFFFFF | badge text |
| `background/veil` | #0A0A0A at 45% | #0A0A0A at 45% | behind a dialog |
| `signal/error` | #C8102E | #FF7D8A | error, action that deletes |
| `signal/ok` | #1A7A25 | #39C946 | written confirmation |
| `accent/text` | `app/text-light` | `app/text-dark` | link, active icon, meter |
| `accent/soft` | `app/soft-light` | `app/soft-dark` | smart search, removable tag |

### Dark theme

In dark, the window stops being colored. The frame and the sidebar are a gray tinted slightly toward the app color, lighter than the panel. The panel is a neutral, darker gray. The exact color stays on the brand plate. Rule and values approved on December 22 in Magpie and Weaver [ph]. Starling and Finch follow the same calculation, but have no dark screens yet [proposal].

| Step | magpie | starling | weaver | finch |
|---|---|---|---|---|
| gray 1 | #252A33 | #2A2832 | #2E2A20 | #322724 |
| gray 2 | #2F343E | #34323D | #38342A | #3D312E |
| gray 3 | #393F48 | #3F3D47 | #433E34 | #473B38 |

| Token | Light | Dark | Use |
|---|---|---|---|
| `chrome/background` | `app/accent` | gray 1 | frame and sidebar |
| `chrome/text` | `app/on-accent` | #FFFFFF | text, icon and focus on the chrome |
| `chrome/text-medium` | `app/on-accent-medium` | #BDBDBD | count on the chrome |
| `chrome/hover` | `app/on-accent-hover` | gray 2 | item under the pointer |
| `chrome/outline` | `app/accent` | gray 1 | 1 outline on the panel and inspector; disappears into the chrome |
| `chrome/active` | #FFFFFF | gray 3 | chosen item in the sidebar |
| `chrome/active-count` | #696969 | #BDBDBD | count of the chosen item |

- The brand plate uses `app/accent` in both themes. In light, it disappears into the window color.
- Tinted gray goes only on the chrome. Panel, block, control, menu and dialog use neutral gray. No background may be pure black.
- The chrome must always be lighter than the panel.
- The gray is a flat color. Do not lay the app color over it with transparency.
- In Finch, the arc does not appear in dark. [proposal]

### Where each color goes

- **`app/accent`**: brand plate, window chrome in light, primary button, switch that is on, checkbox, active tag.
- **`app/on-accent`**: all text and icons on `app/accent`. It is white in Magpie and Starling and black in Weaver and Finch.
- **`accent/text`**: colored text or icon on the panel. Do not use `app/accent` for this: yellow on white is 1.6:1.
- **Neutrals**: everything else.

### Contrast

Text must have 4.5:1 and a shape that informs must have 3:1 ([WCAG 2.2](https://www.w3.org/TR/WCAG22/)). Measurements of the system's pairs:

| Pair | magpie | starling | weaver | finch |
|---|---|---|---|---|
| `on-accent` on `accent` | 5.2 | 5.6 | 12.1 | 5.6 |
| `accent/text` on the light panel | 5.2 | 5.6 | 6.5 | 5.7 |
| `accent/text` on light `accent/soft` | 4.6 | 4.7 | 5.8 | 4.9 |
| `accent/text` on the dark panel | 7.5 | 7.3 | 10.7 | 7.5 |
| `text/strong` on the dark panel | 17.4 | 17.4 | 17.4 | 17.4 |
| `text/weak` on the dark panel | 6.2 | 6.2 | 6.2 | 6.2 |
| `text/weak` on dark `background/control` | 5.0 | 5.0 | 5.0 | 5.0 |
| `chrome/text` on the dark chrome | 14.4 | 14.5 | 14.3 | 14.5 |
| `chrome/text-medium` on the dark chrome | 7.7 | 7.7 | 7.6 | 7.7 |

- `text/weak` must not sit on `background/control-hover` in either theme: it gives 4.3 in light and 4.1 in dark. On hover, weak text becomes `text/medium`.
- `border/strong` must not be the only mark of something on `background/control-hover` (2.7).
- In Finch, the error color and the app color are similar. An error must come with the `alert` icon and a sentence.

### The Finch arc

Finch brings the other three together, so the base of its window shows the family colors, in flat bands. [proposal]

- In light, the chrome is `orange/500`. The bands take up the bottom 42% of the window.
- From top to bottom: `yellow/500`, `green/400`, `blue/500`, `purple/500`.
- Each band enters the one before it through 4 px cells, with the matrix in the "Dither" chapter. For the cell centered at `y`, with the arc running from `y0` to the base `h`:

```
u  = (y - y0) / (h - y0) * 4.5
f  = floor(u)
r  = u - f
band = min(4, f + (1 if max(0, (r - 0.35) / 0.65) > bayer(x, y), else 0))
band 0 = orange, 1 = yellow, 2 = green, 3 = blue, 4 = purple
```

- There must be no text or icon over the bands. If the sidebar is long, the bands start below the last item.
- The arc exists only on the Finch chrome. It does not go on buttons, icons or panels.

## Typography

Sora everywhere, in weights 400 and 600. Use only these two and embed the font in the app.

| Style | Size | Weight | Line height | Letter spacing | Use |
|---|---|---|---|---|---|
| `brand/large` | 128 | 400 | 1.0 | -8% | poster and opening |
| `brand/medium` | 48 | 400 | 1.05 | -8% | cover of a brand section |
| `brand/small` | 18 | 400 | 1.1 | -8% | app name in the sidebar |
| `title/large` | 32 | 400 | 1.2 | -5% | page title, in lowercase |
| `title/medium` | 20 | 400 | 1.3 | -4% | dialog title |
| `title/small` | 15 | 600 | 1.333 | -2% | item name in the inspector, panel title |
| `body/large` | 15 | 400 | 1.6 | -1% | long reading, chat |
| `body/medium` | 13 | 400 | 1.385 | -1% | interface text |
| `label/medium` | 13 | 600 | 1.385 | -1% | button, active item |
| `label/small` | 12 | 400 | 1.333 | 0% | count, caption, tag |

- App names are always lowercase when they appear as a brand. In a sentence, they start with a capital: "Send to Starling".
- `title/large` and `brand/*` stay lowercase. Everything else uses sentence case, with a capital only at the start.
- There must be no all-caps text, no italics in the interface and no underline outside links.
- Numbers that change (count, size, progress) use digits of equal width, if the font has the `tnum` feature. If it does not, reserve the width of the largest value.
- Text that does not fit on one line ends in an ellipsis, and the tooltip shows all of it. In a file name, cut in the middle to keep the extension.
- Long reading: at most 70 characters per line.
- The default text size is 13, the same as Apple's default for the Mac. The smallest is 12, and Apple's minimum is 10 ([Apple](https://developer.apple.com/design/human-interface-guidelines/accessibility)). The size goes from 100% to 200%, with Cmd +, Cmd − and Cmd 0, and the whole interface grows with it, as in a browser. On an open image, these keys change its zoom. The photos of the mosaic grow only up to the widest column, of 320. There are five steps: 100, 125, 150, 175 and 200. [proposal]

### Text next to an icon

- Text has to look centered on the icon, and not small beside it. [ph]
- Align by the baseline, not by the text box. For 12 and 13 text, the baseline sits 4 px below the center of the icon. For `title/small`, 5 px. This way the center of the icon falls between the middle of the lowercase letters and the middle of the capitals. [proposal]
- A label and a count on the same line share the same baseline.
- The app name has only lowercase letters. So the glyph drops 1.5 px from the center of the line and sits in the middle of them.

## Layout

### The window

```
┌ chrome: chrome/background, radius 24, padding 8 ────────────┐
│ sidebar       │ panel                         │ inspector   │
│ 184           │ grows                         │ 240         │
│ plate on top  │ background/panel, radius 16   │ radius 16   │
└───────────────┴───────────────────────────────┴─────────────┘
   between columns: 8
```

- The sidebar has no background of its own: it is the chrome. At its top sits the brand plate, with the window buttons, the name and the glyph.
- The panel has a 44 toolbar at the top: padding 8 and 28 controls.
- The inspector shows the chosen item. With nothing chosen, it shows the summary of the current place. It is never empty.

### Spacing

Only these values: 2, 4, 8, 12, 16, 24, 32. The second level of the sidebar indents 20 because it starts where the icon above ends: that is the width of the icon, not a spacing value.

| Value | Where |
|---|---|
| 2 | between the cells of the meter and between joined buttons |
| 4 | between icon and text; inside menus and segmented controls; between tags |
| 8 | between controls; inside the window; between panels |
| 12 | between cards; inside a button with text |
| 16 | inside a panel with text and inside a dialog |
| 24 | between groups in the inspector |
| 32 | between page sections |

### Heights

20 for tags and icons; 28 for buttons, text fields and items; 36 for dialog and opening buttons and for table rows; 44 for the toolbar and the notice. Off the scale: 24 for the property row, which only shows one piece of data, and 50 for the setting row, which has two lines of text. Blocks and text areas grow with their content.

### Window widths

| Width | What changes |
|---|---|
| 1120 or more | three columns |
| 800 to 1119 | the inspector collapses and opens over the panel, with `float` |
| 560 to 799 | the sidebar collapses too, with the `sidebar` button |
| 344 to 559 | compact window: brand plate on top, 44 high, search and a two-column grid |

The smallest window is 344 × 480. Collapsing a column must not erase the choice or the scroll position. [proposal]

### Item grid

A mosaic with columns of equal width and free height, spacing 12. The number of columns is `floor((width + 12) / (target + 12))`, where `target` goes from 120 to 320 with the slider and starts at 180. The photo keeps its original ratio.

## Device

The target is the Mac, with mouse or trackpad and keyboard. [proposal: reading of the request "think about the device"]

### macOS window

- Use the three native window buttons, with a transparent title bar. The circles in Figma only mark the place: the first starts at x 16 and its center is at y 22. Apple recommends not recreating window frames and controls ([Apple](https://developer.apple.com/design/human-interface-guidelines/windows)).
- The radius of 24 is the one in the design. If the system imposes another radius on the window, accept it and compute the panel's as `window radius − 8`.
- In full screen, the window loses its radius and the panels keep 16.
- The window moves when you drag any empty part of the chrome or the toolbar.
- Inactive window: the chrome keeps its color, the ring and the checkbox become `border/strong`, and waiting animations stop. [proposal]
- Save size, position, open columns and theme on close.

### Menu bar

Every action of the app is also in the menu bar, in this order: app name, File, Edit, Format, View, its own menus, Window, Help ([Apple](https://developer.apple.com/design/human-interface-guidelines/the-menu-bar)). Remove "Format" where there is no text to format.

### Keyboard

| Key | Action |
|---|---|
| Tab and Shift Tab | next and previous control |
| arrows | move inside a list, grid, menu and segmented control |
| Space | quick preview of the item; turn on or off |
| Enter | open; confirm the primary button, unless it deletes something |
| Esc | close the most recent thing: menu, dialog, search, selection |
| Cmd F | search; press again to turn on smart search |
| Cmd N, Cmd W, Cmd Z, Cmd , | new, close, undo, settings |
| Delete | move to Trash, with undo |

- The focus ring appears only when the person uses the keyboard, except on text fields, which always show it.
- Every control must be reachable by keyboard. The order is the reading order: sidebar, toolbar, content, inspector.
- Do not change the meaning of a system shortcut.

### Mouse and trackpad

- The smallest clickable area is 24 × 24 ([WCAG](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html)). The switch, the checkbox and the close button of a tag are drawn smaller: extend the invisible area to 24, without overlapping the neighbor.
- Hover only adds. What appears under the pointer also exists in the context menu and the menu bar.
- Every item has a context menu. Double-click opens. Dragging moves, and with Option copies.
- Pinching changes the size of the thumbnails.
- On a Mac with a touch screen, the clickable area grows to 44 when the input is a finger; the drawing does not change. [proposal]

### Screens

- All measurements are in points. A cell must fall on whole pixels: with fractional scaling, round the cell to the nearest whole number of physical pixels.
- Dither images and icons scale up by nearest neighbor, with no smoothing.
- Follow the system theme by default, with the option to lock light or dark.

### System accessibility settings

| Setting | Response |
|---|---|
| Reduce motion | every animation becomes an instant change; waiting becomes still text |
| Increase contrast | `text/weak` becomes `text/medium`; `border/subtle` becomes `border/strong`; panels get a 1 outline |
| Reduce transparency | nothing changes, because the system uses no background transparency |
| VoiceOver | every control has a name, role and state; an image uses its file name and tags |

## Elevation & Depth

Depth comes from the change of tone. There are three effects in the whole system:

| Effect | Value | Where |
|---|---|---|
| `focus` | 2 ring in `accent/text`, set off 2 by the panel color | keyboard focus and selected item |
| `float` | shadow 0 2 4 black at 8% and 0 16 40 −8 black at 18%, with a 1 outline in `border/subtle` | menu, select list, notice, dialog, extension |
| dither | flat cells, in the "Dither" chapter | motion, brand image, drop border, tip of the progress bar |

On the chrome, focus is a 2 inner outline in `chrome/text`, because the usual ring would disappear into the color. On the selected item of the sidebar, it is in `accent/text`, set off 2 from the edge by the color of the item. [proposal]

Layer order, from bottom to top: chrome; panel; content; scroll bar; collapsed inspector; veil; dialog; menu; notice; tooltip.

## Shapes

| Radius | Name | Components |
|---|---|---|
| 24 | `radius/window` | window |
| 16 | `radius/panel` | panel, inspector, dialog, drop area |
| 12 | `radius/floating` | menu, notice, options panel |
| 8 | `radius/control` | button, text field, card, list item, tooltip |
| 4 | `radius/cell` | tag, checkbox, segmented control option, meter cell |

**The math of the curves.** When two edges are neighbors, the outer radius is the inner one plus the padding: 24 = 16 + 8, 16 = 8 + 8, 12 = 8 + 4, 8 = 4 + 4. This is the principle of [Apple's concentric corners](https://developer.apple.com/documentation/swiftui/concentricrectangle). With padding larger than 8, the component uses the radius of its own role.

- The focus ring sits 4 outward, so its radius is the component's plus 4.
- No container may be a pill, a circle or have a square corner. The person icon also uses radius 8 or 4.
- An image that takes the full width of the panel uses radius 8, with padding 8.
- The switch has radius 8 at height 20; the knob has radius 4 at 12.

## Dither

Dither is the texture of the brand and the material of motion.

### The cell

Every cell in motion is 4 × 4 px, from a button to the whole window. The single size is ph's request [ph], and the value 4 was approved with the animations. A still icon uses a 2 px cell, exactly half.

The front is the band in which the old color and the new one mix. Only the front is drawn in cells. Behind it and ahead of it, the component is a plain rectangle.

| Front | Where |
|---|---|
| 4 cells | switch, checkbox, progress bar, click ring, deletion |
| 6 cells | drop border, each band of the arc |
| 8 cells | button, text field, card, menu, panel |
| 16 cells | whole window |

The grid starts at the top left corner of the component. A flying cell moves in steps of 4 px. [ph] Performance on the Mac still has to be measured.

### The order

The 8 × 8 Bayer matrix decides which cell lights up first. `bayer(x, y) = (M[y mod 8][x mod 8] + 0.5) / 64`, where x and y are the column and the row of the cell:

```
 0 32  8 40  2 34 10 42
48 16 56 24 50 18 58 26
12 44  4 36 14 46  6 38
60 28 52 20 62 30 54 22
 3 35 11 43  1 33  9 41
51 19 59 27 49 17 57 25
15 47  7 39 13 45  5 37
63 31 55 23 61 29 53 21
```

### The corner

A cell whose center falls outside the rounded shape is not drawn. If the library clips to a rounded corner, clip the cells. If it does not, the color underneath shows in the step, and it already has the right curve.

### Brand image

- The cut-out photo becomes a grid of mini glyphs in black and white on the app color. Dark tones use the app glyph; light tones use a dot, a ring and a cross.
- It is a ready-made PNG, one per app and per size. It is not computed on the spot.
- It appears only at first launch, on the About screen, on the website and on posters. It does not go behind content.

### What not to do

- Apply dither over the person's photo, over text or as a panel background. A closing menu is the exception: it leaves whole, with its text.
- Use random noise instead of the matrix.
- Leave dither standing still on a button, text field or card. At rest, the component is plain. The exceptions are the drop border and the tip of the progress bar.
- Confuse it with the weave in the icons: that is a fixed checkerboard, one icon cell in size, and it means search by meaning.

## Motion

There are two ways to move, and each component uses only one. Color and pixel drawing change in cells, in beats. Photos, cards, panels, notices and knobs are not made of pixels: they move continuously, overshoot a little and come back [ph]. Colors are always flat. There are 32 motions in six families, animated and drawn step by step on the Figma page "Regras · movimento". Flat color, a single cell size and the use of curves are ph's requests [ph]; the values and the motions were approved on December 22 [ph].

### How to apply

1. Find the component and the event in the table "Which motion to use". If it is not there, the component changes all at once.
2. Divide the component into 4 px cells and measure `D`, the distance from each cell to the origin, in cells: the edge, the point touched or the start of the outline.
3. Pick the curve from the table "The curves" and compute the order of each cell with the formula below.
4. On each beat, change the color of the cells that have passed the test. If the whole component moves, use no beats and do not round: animate position, width, height and radius on every screen frame, with `curve/spring`.
5. On the last beat, remove the cells and draw the component plain, in its final state.
6. If the person reverses halfway, go back from the current beat. The command runs at the moment of the click and never waits for the motion.

```
N       = total beats of the motion
F       = width of the front, in cells (4, 6, 8 or 16)
p       = curve(beat / N)               distance covered, from 0 to 1
order   = (D(x, y) + F * bayer(x, y)) / (largest D + F)
changed = order < p

moving component, on every screen frame:
position = start + (end - start) * spring(time / duration)
```

### The curves

| Curve | Value | When to use it and why |
|---|---|---|
| `curve/s` | cubic-bezier(0.5, 0, 0.35, 1) | Starts gently, speeds up in the middle and ends gently. A color, a drawing in cells or the whole screen changes state. It is the default curve for cells. |
| `curve/ease-out` | cubic-bezier(0.2, 0.7, 0.3, 1) | Starts fast and ends gently. Something comes onto the screen or answers the hand: hover, click, menu, error, text that appears. The fast start shows that the app heard; the gentle end gives time to read. |
| `curve/ease-in` | cubic-bezier(0.8, 0, 0.9, 0.2) | Starts gently and ends fast. Something leaves for good: a deleted item, a notice that goes away. The gentle start announces what is about to disappear. The fast end frees the screen. |
| `curve/spring` | cubic-bezier(0.3, 0.3, 0.3, 1.4) | Runs, overshoots by about 8% and comes back. A photo, a card or a notice changes place or size. The return gives the component weight and shows where it stops. |
| `curve/spring-short` | cubic-bezier(0.3, 0.3, 0.3, 1.2) | Like the spring, but overshoots only 3%. For a component with little room around it, such as the panel that collapses the sidebar. |

- When in doubt, use `curve/s` for cells and `curve/spring` for a moving component.
- Do not use constant speed. The exception is a component that follows the hand, such as dragging, a slider and scrolling: it has no curve and no animation.
- The spring overshoots only once. On a path longer than 140 px, limit the overshoot to 12 px. The component never touches the edge of its container.
- The curve changes how far things move per beat. It does not change the cell size or the beat time, and it creates no color in between.
- The same division exists in [Material Design](https://raw.githubusercontent.com/material-components/material-components-android/master/docs/theming/Motion.md) and in [IBM's Carbon](https://carbondesignsystem.com/elements/motion/overview/): one curve for what stays on screen, one for what enters and one for what leaves.

### Timing

A beat lasts 1/30 of a second: 2 frames on a 60 Hz screen, 4 on a 120 Hz screen. Motion has to be noticed: do not use shorter times than these. The values were approved on December 22 [ph].

| Token | Value | Use |
|---|---|---|
| `duration/text` | 6 beats, 200 ms | text, icon, tooltip and count coming in |
| `duration/response` | 10 beats, 333 ms | hover, notice rising, collapsing a panel, menu closing |
| `duration/swap` | 14 beats, 467 ms | turning on, choosing, opening a menu, opening a folder |
| `duration/notice` | 14 beats, 467 ms | click, error, drop |
| `duration/slide` | 12 beats, 400 ms | photo and card changing place or size |
| `duration/content` | 25 beats, 833 ms | image, search, item leaving, new block |
| `duration/crossing` | 36 beats, 1200 ms | moving to a folder, going to another app, theme |
| `duration/brand` | 64 beats, 2133 ms | opening and arc |
| `duration/wait` | 84 beats, 2800 ms | one loop of waiting |

### Which motion to use

| Component | Main event | Other event |
|---|---|---|
| Button and icon button | hover: Sweep | click: Peck |
| Menu command and navigation item | hover: Sweep | click: Peck |
| Tab and segmented control | change: Leap | hover: Sweep |
| Switch | change: Trail | none |
| Popup menu | open: Unfold | close: Unfold in reverse |
| Select, dialog, tooltip | open: Unfold | close: disappears at once |
| Checkbox | check: Landing | uncheck: disappears at once |
| Text field and text area | error: Warning | hover and focus: change at once |
| Search box | smart mode: Sniff | plain text: no animation |
| Color swatch and property row | copy: Echo | none |
| Favorite star | mark: Sparkle | unmark: changes at once |
| Item card | load: Arrival | choose: Landing |
| Item card | open: Dive | delete: Unravel |
| Item card | move: Migration | drag several: Flock |
| Item grid | change view: Formation | wait: Breathe |
| Folder in the sidebar | open: Branch | receive a file: Nest |
| Drop area | file over it: Nest | none |
| Notice | enter and leave: Perch | progress: Measured flight |
| Window | collapse sidebar: Wing | change theme: Nightfall |
| Weaver block | insert: Weave | delete: Unravel |
| Weaver notes | link: Thread | none |
| Image in Starling | generate: Murmuration | vary: Brood |
| Finch | open: Arc | think: Trill |
| Sound | play and dictate: Song | none |
| Between apps | send: Glyph flight | first time: Reveal |

### Family: sweep

A front of cells crosses the component in a straight line. Use it when something changes state or content.

**Sweep.** Response: 10 beats. **Curve:** ease-out. **When:** the pointer enters the component. **How:** The front starts from the side where the pointer came in and changes the background color to the hover color. In the first beat it already covers a good part, which is why the button seems to answer at once. When the pointer leaves, the previous color comes back from the side it left by. **Where:** button, icon button, menu command, tab, navigation item, select. **Not for:** a card with a photo, a text field and a table row: there hover changes the color at once. Front: 8 cells. **Reduced motion:** the color changes at once.

**Trail.** Swap: 14 beats. **Curve:** S curve for the color, spring for the knob. **When:** the person turns something on or off. **How:** The knob slides continuously, overshoots a little and comes back. The color comes behind it, in cells. To turn off, everything returns in reverse order. **Where:** switch and setting row. **Not for:** the slider: it follows the hand, with no animation. Front: 4 cells. **Reduced motion:** the knob appears in its final position.

**Arrival.** Content: 25 beats. **Curve:** ease-out. **When:** the thumbnail has finished loading. **How:** Before that, the card has the photo's main color. The front moves from the top left corner to the bottom right and reveals the photo. Each card starts 3 beats after the one before, up to the sixth; the rest start together with it. **Where:** item card, inspector image, page cover in Weaver. **Not for:** a photo that is already in memory: it appears ready. It also does not animate during scrolling. Front: 8 cells. **Reduced motion:** the photo appears ready.

**Sniff.** Content: 25 for the search and 25 for the result. **Curve:** S curve for the search, ease-out for the result. **When:** smart search runs and the result arrives. **How:** A band of cells crosses the search box from left to right. Then the front covers the cards that do not match with gray. When it ends, the grid rearranges at once. **Where:** search box in smart mode and color filter. **Not for:** plain text search: it answers each letter and does not animate. Front: 8 cells. **Reduced motion:** the result appears ready.

**Unravel.** Content: 25 beats, plus 400 ms to close the gap. **Curve:** ease-in to leave, spring to close. **When:** the person deletes an item. **How:** The photo disappears from bottom to top, slowly at first and then all at once. One in every three cells falls, gaining speed, in the photo's main color. Then the neighbors slide to close the space, overshoot a little and come back. **Where:** item card, list row, removed tag, Weaver block. **Not for:** deleting more than 12 items: they all disappear at once. Front: 4 cells. **Reduced motion:** the item disappears and the space closes.

**Measured flight.** That of the task itself. **Curve:** ease-out on each advance. **When:** a task has a beginning, a middle and an end. **How:** The bar is 2 cells high. When the task advances, the tip runs to the new value and brakes, in 18 beats. The last 4 cells stay broken up while the task runs. At 100%, the tip closes. **Where:** progress bar, notice, generation steps in Starling. **Not for:** a task of unknown duration: use Breathe or Murmuration. Front: 4 cells. **Reduced motion:** the bar advances without the broken tip.

**Nightfall.** Crossing: 36 beats. **Curve:** S curve. **When:** the theme changes between light and dark. **How:** The new color rises up the panel. The chrome changes along with it, and the app color stays only on the brand plate. Text and cards change color as the front passes over them. Going to light, the front goes down. **Where:** panel, inspector and dialog, all together. **Not for:** an automatic system change while the window is in the background. Front: 8 in the design, 16 in the real window. **Reduced motion:** the theme changes at once.

**Wing.** Response: 333 ms. **Curve:** short spring. **When:** the sidebar or the inspector collapses. **How:** The edge of the panel slides continuously, with no cells. The cards widen along with it, on the same curve. The panel overshoots only a little and comes back, without touching the edge of the window. **Where:** window: sidebar and inspector. **Not for:** resizing the window with the mouse: the edge follows the hand. It uses no front. **Reduced motion:** the panel changes width at once.

**Weave.** Content: 25 beats, plus 200 ms for the text. **Curve:** ease-out. **When:** a new block enters the page. **How:** Horizontal threads come in from both sides, alternating. Vertical threads cross over them, in a second yellow. The weave becomes the plain background of the block and the text comes in gently. **Where:** Weaver: new block, block dropped on the grid, change of page mode. **Not for:** text being typed and a block that only changes place. Front: threads of 1 cell. **Reduced motion:** the block appears ready.

**Thread.** Content: 25 beats. **Curve:** S curve. **When:** the person links two notes. **How:** A line 1 cell wide leaves the first note and reaches the second. The path itself is an S: it leaves straight, crosses over and enters straight. The destination note lights up when the line touches it. **Where:** Weaver: links between notes and the grid map. **Not for:** a map with many links as it opens: they appear ready. It uses no front. **Reduced motion:** the line appears ready.

**Arc.** Brand: 64 beats. **Curve:** ease-out. **When:** Finch opens. **How:** The four family colors rise from the base of the chrome, one band at a time, and settle slowly into place. Each band enters the one before it through cells. **Where:** Finch: window chrome, once per launch. **Not for:** the other three apps, Finch in the dark theme and Finch when the window only comes back to the front. Front: 6 cells per band. **Reduced motion:** the bands appear already in place.

**Reveal.** Brand: 64 beats. **Curve:** S curve. **When:** the app opens for the first time. **How:** The app's bird appears starting from the head, in black and white on the app color. The sentence stays still from the start. **Where:** first launch and the About screen of the four apps. **Not for:** later launches and waiting screens. Front: 8 cells. **Reduced motion:** the bird appears ready.

### Family: radiate

The cells spread from a point. Use it when the person touched a precise place.

**Peck.** Notice: 14 beats. **Curve:** ease-out. **When:** the person clicks. **How:** A ring of 4 cells leaves the point touched and vanishes at the edge. The command runs in the first frame, without waiting for the ring. **Where:** button, icon button, menu command, tag, color swatch. **Not for:** a click from the keyboard, which has no touch point, and a click to place the cursor in text. Front: 4 cells. **Reduced motion:** nothing beyond the pressed color.

**Unfold.** Swap: 14 beats to open. Response: 10 beats for the menu to close. **Curve:** ease-out for both. **When:** a menu or list opens, and when the menu closes. **How:** The surface takes shape starting from the button that called it. When the background of a row is almost complete, its icon and text gain opacity and rise 4 px, in 200 ms. The second row starts 67 ms later. The shadow grows with it. The menu closes by the reverse path [ph]: already in the first frame it breaks into cells, from the farthest side to the point it came from. A cell that disappears takes with it the piece of background, border, shadow, text and icon that is in it, so nothing is left loose and no empty box remains. Only the picture takes time: the action runs, focus returns and the click passes to what is underneath at the same instant. An open submenu disappears in the same wave. Select, dialog and tooltip still disappear at once. **Where:** popup menu, floating surface, select list, dialog and tooltip. **Not for:** a submenu: it opens ready, so as not to slow the path of the pointer. Front: 8 cells. **Reduced motion:** the surface appears ready and disappears at once.

**Sparkle.** Content: 25 beats. **Curve:** ease-out. **When:** the person marks a favorite. **How:** The star fills on the fourth beat. Four white rays and four dots in the app color jump out, brake and lose cells until they vanish. **Where:** Magpie: star on the card and in the inspector. Only when marking. **Not for:** unmarking a favorite, marking several at once and rating. It uses no front. **Reduced motion:** the star changes to filled.

**Echo.** Content: 25 beats. **Curve:** ease-out. **When:** the person copies a color or a value. **How:** Two square outlines leave the swatch, in the copied color, and lose cells as they brake. The "Copied" tooltip comes in gently, in 200 ms, and stays 2 seconds. **Where:** color swatch, palette, property row, code in Weaver. **Not for:** copying a file or an image: there the written notice is enough. It uses no front. **Reduced motion:** only the "Copied" tooltip.

### Family: outline

The cells run along the edge. Use it to call attention to the component without touching what is inside.

**Landing.** Swap: 14 beats. **Curve:** ease-out. **When:** the person chooses an item. **How:** The checkbox takes shape from the center outward. At the same time, the 2 px ring runs around the outline of the card, starting from the checkbox. It is born with the thickness and the round corners of the end state; only the tip is broken into 4 px pieces. **Where:** item card, page card, checkbox. **Not for:** selecting all or dragging over an area: the checkboxes appear at once. Front: 8 pieces on the ring, 4 cells on the checkbox. **Reduced motion:** ring and checkbox appear ready.

**Warning.** Notice: 14 beats. **Curve:** ease-out. **When:** the value will not do. **How:** The 2 px outline travels around the border from left to right. It is born with the thickness and the round corners of the end state; only the tip is broken into 4 px pieces. The icon and the sentence come in gently, in 200 ms. The text field does not shake. **Where:** text field, number field, text area, select. **Not for:** while the person is still typing: validate when focus leaves the field. Front: 8 pieces. **Reduced motion:** outline and sentence appear ready.

**Nest.** Notice: 14 beats. **Curve:** ease-out. **When:** a file passes over the area. **How:** The dashed border closes, changes color and grows up to 6 cells inward, denser on the outside. If the file leaves, it goes back in the same order. **Where:** drop area, sidebar folder, empty space on the Weaver grid. **Not for:** a file the app does not open: the border does not change and the cursor says so. Front: 6 cells. **Reduced motion:** the border turns solid, 1 cell wide.

### Family: fly

The cells leave their place and land somewhere else. Use it when something goes from one point to another.

**Migration.** Crossing: 36 beats. **Curve:** S curve. **When:** an item goes to a folder. **How:** The card breaks into up to 60 cells, in three colors taken from the photo. They lift off slowly, cross fast in an arc and land slowly in the folder. The folder lights up when the last ones arrive, and only then does the count change. **Where:** moving to a folder, adding from Firefox, sending a file from Starling to Magpie. **Not for:** dragging to the folder by hand: the person has already made the path. Use only the folder lighting up. It uses no front. **Reduced motion:** the count changes and the folder lights up.

**Glyph flight.** Crossing: 36 beats. **Curve:** S curve. **When:** one app calls another. **How:** The 17 cells of the glyph take off, turn and land as the other app's glyph. The chrome color changes starting from the glyph, and the name changes gently: one leaves at the start and the other comes in at the end. In the dark theme, only the brand plate changes color. If the new glyph has fewer cells, the spare ones land on top of another. **Where:** "Send to" buttons and result cards in Finch. **Not for:** switching apps through macOS. Front: 8 cells. **Reduced motion:** color, glyph and name change at once.

**Murmuration.** Wait: a loop of 84 beats, plus 25 at the end. **Curve:** continuous S, ease-out at the end. **When:** Starling generates an image. **How:** A flock of 150 cells flies together, like starlings at dusk. It speeds up and slows down twice per loop, without stopping. When the image is ready, the flock opens and the image appears from the center outward. **Where:** Starling: the place of the image being generated. One flock at a time; the other variations use Breathe. **Not for:** lists, screen backgrounds and waits of less than 1 second. Front: 8 cells, at the end. **Reduced motion:** a plain card with "Step 9 of 12".

### Family: walk

The whole component changes place or size, with no cells and no beats. It moves continuously, overshoots a little and comes back.

**Leap.** Swap: 467 ms. **Curve:** ease-out in front, spring behind. **When:** the person changes the active option. **How:** The leading side of the marker runs and brakes in place. The trailing side leaves 67 ms later, overshoots a little and comes back. The marker stretches on the way and shrinks for an instant on arrival, without leaving its track. **Where:** segmented control, tab, page mode in Weaver. **Not for:** a navigation item in the sidebar: there the background changes at once. It uses no front. **Reduced motion:** the marker appears on the new option.

**Branch.** Swap: 467 ms. **Curve:** spring. **When:** the person opens a folder in the sidebar. **How:** The rows below move down continuously, overshoot a little and come back. Each child folder comes in gently when there is room for it. To close, the path is the reverse. **Where:** folder with subfolders, inspector section, collapsible group in Weaver. **Not for:** a list with more than 12 children: it opens at once. It uses no front. **Reduced motion:** the folder opens ready.

**Formation.** Slide: 400 ms per card, 633 ms in total. **Curve:** spring. **When:** the person switches from mosaic to list. **How:** Each card slides and changes size to its new position, overshoots a little and comes back. It leaves 33 ms after the one before. The row text comes in gently when the card arrives. Only the visible ones move. **Where:** changing the view, changing the sort order, search results. **Not for:** changing the window width and scrolling. It uses no front. **Reduced motion:** the new grid appears ready.

**Dive.** Slide: 400 ms. **Curve:** spring. **When:** the person opens an item. **How:** The photo grows from its place to a little beyond the final size and comes back. Position, width, height and radius change together, continuously. To close, it returns to the card it came from. **Where:** item card, quick preview with the space bar, cover in Weaver. **Not for:** an item opened from another app: it already appears large. It uses no front. **Reduced motion:** the photo appears large.

**Flock.** Slide: 400 ms per card, 533 ms in total. **Curve:** spring. **When:** the person drags several items together. **How:** The cards run to the cursor, overshoot a little and come back, stacked 8 px apart. Each one leaves 33 ms after the one before. The count comes in gently at the end. With more than 3 items, only 3 cards appear in the stack. **Where:** multiple selection in Magpie, blocks in Weaver. **Not for:** dragging a single item: it follows the hand, with no stack. It uses no front. **Reduced motion:** the stack appears ready.

**Perch.** Response: 333 ms to enter and 333 ms to leave. **Curve:** spring to enter, ease-in to leave. **When:** a notice appears and goes away. **How:** It rises from the base of the panel, overshoots a little and settles back into place. After the reading time, it goes down: it starts slowly and ends fast. **Where:** notice. **Not for:** an error in a text field, which uses Warning, and a question that requires an answer, which uses a dialog. It uses no front. **Reduced motion:** the notice appears and disappears at once.

**Brood.** Slide: 400 ms per card, 500 ms in total. **Curve:** spring. **When:** one image becomes four variations. **How:** The four leave from the place of the first one, each 33 ms after the other, overshoot a little and come back to the grid. This way the person sees where they came from. **Where:** Starling: variations and image batches. **Not for:** images unrelated to each other: use Arrival. It uses no front. **Reduced motion:** the four appear in the grid.

### Family: repeat

The drawing goes back to the start. Use it only while the app is waiting or listening.

**Breathe.** Wait: a loop of 84 beats. **Curve:** S curve. **When:** the content has not arrived yet. **How:** A band of 16 cells passes over all the cards as if they were a single component. It comes in slowly, crosses fast and leaves slowly, like a breath. **Where:** placeholder card, empty list and inspector during loading. **Not for:** a wait of less than half a second: show nothing. Front: 8 on each side. **Reduced motion:** a plain, still card.

**Song.** For as long as there is sound. **Curve:** ease-out to rise, S curve to fall. **When:** sound is playing or being recorded. **How:** Each bar is 1 cell wide. It rises fast with the sound and falls slowly. The height follows the volume and is rounded to whole cells. **Where:** audio preview in Magpie, dictation in Finch and in Weaver. **Not for:** an audio file that is not playing: show the fixed waveform. It uses no front. **Reduced motion:** a fixed waveform and the time in numbers.

**Trill.** Wait: a loop of 84 beats. **Curve:** ease-out to rise, ease-in to fall. **When:** Finch is thinking. **How:** Three pieces of 2 × 2 cells, in the colors of the three apps it consults, hop one after another. They rise fast and brake at the top; they fall slowly and gain speed. **Where:** Finch: chat, before the first word of the reply. **Not for:** a reply that has already started: the text itself shows the progress. It uses no front. **Reduced motion:** three still pieces and "Thinking".

### Rules

- At most one large-area animation at a time. In a list, animate only what is visible; more than 12 items arrive together, with no queue.
- The duration does not grow with the size of the component.
- Text does not break into cells and does not appear all at once. It gains opacity and rises 4 px, in `duration/text`. The exception is a closing menu: there the text leaves with the cell it is in. In motion, only text, icons, tooltips and shadows may use opacity. At rest, only a disabled component uses it, at 40%.
- An outline that runs along the edge is born with the thickness and the round corner of the end state. Only the tip is broken into 4 px pieces.
- Only waiting repeats. It stops when the window loses focus and, after 5 s, gains a text that says what is happening ([WCAG 2.2.2](https://www.w3.org/WAI/WCAG21/Understanding/pause-stop-hide.html)).
- Nothing flashes more than three times a second ([WCAG 2.3.1](https://www.w3.org/WAI/WCAG22/Understanding/three-flashes-or-below-threshold.html)).
- Do not animate scrolling, typing, dragging a divider or resizing the window.
- With no animation running, the app must not request new frames.

## Components

Measurements in points. "Ids" are from Figma. States that are not listed follow this table.

| State | Common rule |
|---|---|
| hover | one tone above the background, with Sweep on buttons |
| pressed | same as hover, with Peck |
| focus | `focus` effect; on the chrome, inner outline |
| active | its own background and weight 600; filled icon, if there is one |
| disabled | the whole component at 40%, no hover and out of the Tab order; the tooltip says why |
| loading | the component keeps its size; the text becomes a verb in progress, "Importing" |

### Actions

**Button** `2:98`. Height 28 or 36, radius 8, padding 8 on the left and 12 on the right with an icon; 12 on both sides without an icon. Icon 20, gap 4, text `label/medium`.

| Kind | Background | Hover | Text | Use |
|---|---|---|---|---|
| primary | `app/accent` | `app/accent-hover` | `app/on-accent` | the main action, one per panel |
| secondary | `background/control` | `background/control-hover` | `text/strong` | the others |
| ghost | none | `background/control` | `text/strong` | low-weight action, inside a list or a bar |

- Do: a verb in the text, "Create folder". Don't: "OK", "Yes", two primary buttons side by side or a button with only the error color.

**Icon button** `2:117`. 28 × 28, radius 8, icon 20. `Host` is panel, chrome or plate. Active: `accent/soft` on the panel, `chrome/active` on the chrome. It always has a tooltip and an accessible name.

**Popup menu** `4:294` and **floating surface** `22:237`. Radius 12, padding 4, `background/floating`, `float` effect. Width from 180 to 320. It opens 4 below the button and flips upward if it does not fit. More than 9 items call for groups.

**Menu command** `4:255`. Height 28, radius 8, padding 4 and 8. Icon, text `body/medium`, shortcut in `label/small` `text/weak`. A command that deletes uses `signal/error` and comes last, after a divider.

**Group title** `22:234`. Height 28, `label/small`. Three places: panel, menu and chrome. **Divider** `22:235`. A 1 line in `border/subtle`, with 4 above and below. Prefer space to a divider.

### Input

**Search box** `2:158`. Height 28, width from 240 to 480. A single box for both modes. The "Smart" button, 20, turns on search by meaning: the background becomes `accent/soft`, the icon becomes `meaning` and the button takes the app color. The mode stays as the person left it. Text search answers each letter; smart search answers 300 ms after the last one.

**Text field** `2:126`, **text area** `22:221`, **number field** `22:214`. Background `background/control`, radius 8, padding 8, `body/medium`. At rest, no outline. On focus, panel background and ring. On error, a 2 inner outline in `signal/error` and a sentence below. The placeholder inside the field does not replace the label. In the number field, the arrow adds 1, and with Shift adds 10.

**Select** `2:139`. Like the text field, with the `down` arrow on the right. The list is a floating surface as wide as the select. With up to 3 short options, prefer the segmented control.

**Segmented control** `2:229`. Height 28, radius 8, padding 4; option of 28 × 20, radius 4. The active one has `background/panel` and the icon in `accent/text`. From 2 to 5 options, all visible.

**Switch** `2:234`. 36 × 20, radius 8, padding 4, knob of 12 with radius 4. Off `border/strong`, on `app/accent`. It takes effect at once. If the change only takes effect after confirming, use a checkbox.

**Checkbox** `2:239`. 20 × 20, radius 4. Empty: 1 outline in `border/strong`. Checked: `app/accent` with the app glyph at 10. Partial: a 10 × 2 dash. The glyph replaces the check mark in all apps.

**Slider** `4:355`. Track of 4, knob of 12 with radius 4. The filled side uses `accent/text`. The tooltip shows the value while dragging.

**Setting row** `22:222`. Label, optional help and switch. The whole row is clickable.

### Navigation

**Window** `22:309`. The skeleton in the "Layout" chapter, with three spaces for content.

**Navigation item** `2:198`. 184 × 28, radius 8, padding 4 and 8; level 2 indents to 20. On the chrome: text in `chrome/text`, count in `chrome/text-medium`. Active: `chrome/active`, text in `label/medium`, icon in `accent/text`. At most two levels in the sidebar; the rest opens in the panel.

**Tab** `22:275`. Height 28, radius 8, padding 12, gap 4 between tabs. The active one has `background/control` and weight 600. It switches the view of the same content, not the place.

**Breadcrumbs** `22:276`. Previous level in `text/medium`, current one in `label/medium`. Above three levels, the middle ones become an ellipsis with a menu.

**Scroll bar** `22:308`. On top of the content, 2 from the edge. Width 4, and 8 under the pointer. It disappears when still, unless macOS is set to always show it.

**Window controls** `4:359`. Only the place of the native buttons.

**Brand plate** `44:4633`. Background `app/accent` in both themes, text and icon in `app/on-accent`, radius 16. In the sidebar, 184 × 80. At the top of the narrow window, height 44. Inside it, the icon button uses `Host` plate.

### Content

**Item card** `4:88`. Photo with radius 8, no frame and no shadow. Caption of 16, 4 from the photo: name in `text/strong` and format in `text/weak`. Under the pointer, two actions in the top right corner. Selected: ring, checkbox in the top left corner and name in `accent/text`. Duration or 3D badge: `badge/background` with `badge/text`, height 20, radius 4.

**Placeholder card** `22:302`. The size of the final card, in `background/control`. The content must not push the screen when it arrives.

**Tag chip** `2:167`. Height 20, radius 4, padding 8, `label/small`. Normal, active (filter on) and removable, with `icon-16/close`.

**Property row** `4:101`. A row of 24: name in `text/weak` on the left, value in `text/strong` on the right. Clicking the value copies it.

**Palette** `4:98` and **color swatch** `4:91`. Palette: up to 6 colors, from the most present to the least, height 28, radius 8. Swatch: 20 × 20, radius 4. A nearly black color gets a 1 outline in `border/swatch`. Clicking copies the color code.

**Glyph** `1:312`. 20 × 20, in 5 × 5 cells of 4. The drawing follows `app/glyph`: switching the app mode switches the glyph. It appears on the plate, in the checkbox and on whatever leads to another app. The frame is also the Magpie application icon, and the weave, Weaver's. The glyph is not the logo. [ph]

**Meter** `4:138`. Five cells of 12, radius 4, gap 2. It serves for the rating and for similarity. Do not show similarity as a percentage, because the number means nothing to the person.

**Table cell** `18:2509`. Weaver only. Header 28, row 36, divider only at the bottom. Text on the left, numbers on the right.

### Feedback

**Notice** `4:351`. Height 44, radius 12, at the base of the panel, 16 from the edge. One at a time. A long task shows progress. A notice with "Undo" stays 10 s and does not go away while the pointer is over it.

**Progress bar** `4:239`. 144 × 8: 36 cells of 4 × 4 per row, in two rows, joined and with no radius. The filled part uses `accent/text` and the rest uses `background/control-hover`. The last 4 filled columns stay broken up while the task runs and close at 100%. The width grows in steps of 4. With no known total, use a written count, not a bar that goes back and forth.

**Tooltip** `4:296`. `background/inverse`, height 28, radius 8. It appears after 500 ms, or at once if another has just closed. Name of the control and shortcut, with no period.

**Dialog** `22:249`. Width 440, radius 16, padding 16, `background/floating` with a 1 outline in `border/subtle`, over `background/veil`. A title that is a question, one sentence, up to two 36 buttons with the main one on the right. Focus starts on the first text field. When the action deletes, focus starts on "Cancel". If the action can be undone, do not ask: do it and offer "Undo".

**Drop area** `22:291`. Radius 16. While waiting, a border of 4 px cells in `border/strong`. With a file over it, the border grows up to 24 inward, 6 cells, in `accent/text`. Redraw the border at each size, without stretching it.

**Empty state** `22:292`. Icon at 40 in `text/weak`, title in `title/small`, one sentence and one button. It says what is missing and how to start.

### When a component is missing

1. Try to compose it from the ones that exist.
2. If that is not possible, create it with the tokens: choose the radius by role, the height among 20, 28 and 36, and the background among those of `theme`.
3. Define all the states in the common table, in both themes and in all four apps.
4. Put it in the shared library, never inside an app, and tell ph.

## Icons

Version 1 applies: 9 × 9 blocks, a single thickness. [ph] The rules below were measured on its icons.

### Rules

1. A single grid: at most 9 × 9 blocks of 2 px, in a 20 px box. Never use half a block.
2. A single thickness: every line is 1 block. There is no thinner line inside. [ph]
3. Similar weight: close to 27 filled blocks per outline icon, between 12 and 49. Filled icons have between 33 and 64.
4. A round corner is one block fewer. A frame loses 1 block at each corner; a circle loses 2, in a step.
5. An outline diagonal touches only at the corner. A loose sign, such as the X, the small arrow and the check mark, is 2 blocks wide at each step.
6. A part less than 4 blocks on a side is filled, with no hole that would close up at actual size.
7. Only one detail inside the frame, at the optical center, with at least 1 empty block around it.
8. A symmetrical object has an odd width, so that there is a block on the axis. Fill 9 blocks in height or width, except for signs.
9. What does not fit in 9 × 9 loses parts. Keep the silhouette and the stroke that identifies it.
10. Sizes: 20 px and its whole multiples, such as 40. At 16 px, use the `icon-16/` components.
11. The icon has a single color, inherited from the text (`currentColor` in SVG, the `text/strong` variable in Figma). Minimum contrast of 3:1 with the background, except on a disabled control. On Weaver yellow, use black.
12. Outline is the default. The `-filled` version marks a selected or turned-on item, together with another signal, such as the background color.
13. The checkerboard weave means that the app uses intelligence: search by meaning and smart folder. It has no other use.
14. An icon with no label is only for a frequent action, always with a tooltip on hover and an accessible name. The clickable area is at least 24 × 24 px.

### What not to do

- Use a size off the list, which gives a broken block.
- Rotate by angles that are not multiples of 90 degrees, skew or stretch.
- Apply a radius, shadow, gradient or extra outline to the icon.
- Leave a smudge where there was a hole, or two lines without 1 empty block between them.
- Redraw the folder or the frame in each variation: copy the fixed part.
- Approve an icon only when enlarged. Check it at 20 px.
- Use the weave as decoration, a disabled state or loading.
- Use the filled version just to add emphasis. Play, pause, stop, quote and action are filled by nature.
- Use the sparkle (`action`) without a label, or for smart search.

### Fixed parts

Copy them exactly. `.` is empty and `#` is a block.

```
frame       circle      page      folder      person      balloon     window
.#######.   ..#####..   .####..   .###.....   ...###...   .#######.   .#######.
#.......#   .#.....#.   #...##.   #...####.   ..#...#..   #.......#   #.#.#####
#.......#   #.......#   #...###   #.......#   ..#...#..   #.......#   #########
#.......#   #.......#   #.....#   #.......#   ..#...#..   #.......#   #.......#
#.......#   #.......#   #.....#   #.......#   ...###...   #.......#   #.......#
#.......#   #.......#   #.....#   #.......#   .........   .#..####.   #.......#
#.......#   #.......#   #.....#   .#######.   .#######.   .#.#.....   .#######.
#.......#   .#.....#.   #.....#               #.......#   .##......
.#######.   ..#####..   .#####.               #.......#
```

- **Arrow:** shaft of 1 block, head 5 wide in 2 rows: `..#..` / `.###.` / `#.#.#` / `..#..`. Diagonal head: an L-shaped corner with a stepped shaft.
- **Arrow or sign in a frame or circle:** at most 5 × 5, in the center.
- **Loose letter:** 5 × 9 (M and W with 7, I with 3). **Letter in a circle:** 3 × 5 (M, N, W with 5 × 5 if it fits without touching).
- **Face:** circle with eyes at x 3 and 5 (2 blocks high at y 2 and 3, or 1 block), mouth at y 5 and 6.
- **Action badge, bottom right, separated from the rest by 1 empty block** (the outline opens there): plus `.#.` / `###` / `.#.`; minus `###`; X `#.#` / `.#.` / `#.#`.
- **Off (-off):** a diagonal stroke of 9 blocks, from the top left corner to the bottom right, with the blocks next to the stroke cleared. See `bell-off`.
- **Alignment:** a ruler of 9 blocks and filled bars. See `align-end-horizontal`.
- **-solid and -glyph:** filled silhouette; the inner detail becomes a 1-block void. If both give the same drawing, that is fine.

### Names and uses

In components, the name is `icon/<name>`. In files, it is `<name>.svg`.

**Search and organize:** search (text search); meaning (search by meaning, find similar); filter; sort; library (everything); inbox (items to organize); recent; tag; duplicate (duplicate files); folder; smart-folder; star (favorite); pin.

**File types:** image; video; audio; model3d; font; note; link; color (color or palette).

**View and navigate:** home; mosaic; grid; list; sidebar (show or hide the sidebar); browser (Firefox extension); down; up; right; left; show; hide; options (more actions).

**Act:** plus (add, increase); minus (decrease); close; check (confirm); import; export (send to another app); open-external (open in another app or window); copy; edit; trash; undo; redo; refresh; lock.

**Create, in Starling:** action (generate); model (AI model); seed; enlarge; cut; play; pause; stop.

**Write, in Weaver:** heading; line (page in lines); blocks (page in blocks); task; table; quote; code; drag (handle); calendar.

**Talk, in Finch:** chat; microphone; send; connect (integration).

**System:** gear (preferences screen); sliders (controls of the current context); person; bell (notifications); info; help; alert (attention).

**Have a filled version (`-filled`):** library, inbox, recent, tag, folder, trash, star, pin, note, home, bell, chat.

**16 px components already made (`icon-16/`):** search, plus, close, check, down, up, right, left.

**Off the list:** the Figma page "Regras · ícones" has 705 more icons, named `biblioteca/<English name>`. If there is an `icon/` with the same meaning, use the `icon/`.

### Files

- The library drawings start from Pixelarticons, by Gerrit Halfmann, MIT license. Keep the license notice with the files.

### Open questions

- [open] ph's assessment of the 705 extra icons.
- [open] Recognition: no icon has been tested with people.

## Interface text

- US English, with "you", no slang and no emoji.
- Sentence case. No exclamation marks.
- A button is a verb. So is a menu command. The title of a place is a noun.
- Use macOS words and one term for each idea: Trash, Finder, Settings; "move to Trash", "put back", "empty Trash", "delete permanently"; "add" or "import"; "backup" and "restore".
- An error says what happened and what to do next: "This format doesn't open here. Convert it to PNG or JPG."
- Never blame the person and never show an error code on its own.
- Numbers with US separators: 2,481 items, 18.4 GB. Short date: Dec 17, 2026.
- Say where the data is when there is doubt: "Everything on this Mac".

## What changes in each app

### Magpie

It has Eagle's features in a compact version, the Firefox extension and search by meaning with EmbeddingGemma 2. [ph]

- Central component: a mosaic of cards. The inspector is always tied to the item.
- Smart search shows similarity on the meter and says in one sentence why the item appeared.
- The model reads text, image, video and audio ([Google](https://ai.google.dev/gemma/docs/embeddinggemma/model_card_2)). To find 3D models, generate images of them and index the images.
- The extension uses the same components in a 320 window, with radius 16.

### Starling

- Central component: the generated image. The prompt sits at the base of the panel, in a `background/inset` block with radius 12, with the "Generate" button and the `action` icon.
- Progress counts steps, "Step 9 of 12", and never only a percentage.
- What is generated appears in Magpie without exporting. [ph]

### Weaver

Three page modes, chosen by the person: lines, blocks and grid. [ph] Its own components, on the page "Peças · Weaver":

| Component | Id | Rule |
|---|---|---|
| Page mode | `18:670` | in the center of the panel bar, with icon and label |
| Block | `18:705` | the width comes from the container and the height comes from the text |
| Block handle | `18:711` | only on the block under the pointer, on the left |
| Line | `18:763` | number in a 40 margin; only the cursor's line shows the Markdown marks |
| Mode card | `18:2276` | one per mode, in the panel that opens on switching; the active one uses `app/accent` |
| Column meter | `18:2333` | from 2 to 12 columns; clicking a cell marks the last one |
| Grid selection | `18:2181` | 4 outside the item, radius 12, with the size in columns × rows |
| Grid map | `18:2338` | page in miniature; the filled cells are the item |
| Page card | `18:2514` | `background/panel` over a `background/inset` column, no shadow |
| Grid cell | `67:30` | empty, outline only; under the pointer, `accent/soft` and the plus icon |
| Empty block | `67:43` | invitation "Write or type /", which disappears at the first key |
| Command palette | `67:154` | 320 wide; list up to 350, scrollable; footer with the keys |

- Page text in `body/large`. Switching modes must not delete or reorder content.
- In grid mode, clicking an empty cell creates a block there. After that, the person only resizes it. [ph] The block is born with 1 cell, chosen and with the text cursor inside. Clicking and dragging already draws the size. [proposal]
- Typing / opens the command palette, in all three modes. [ph] It opens only at the start of a line or after a space, next to the cursor, and filters as the person types. Arrows choose, Enter inserts, Esc closes and leaves the slash as text. [proposal]
- The palette never leaves the window: with no room below, it opens to the side or above. [proposal]

### Finch

- Central component: chat. What the person says is on the right, in `background/control`, radius 12. The reply has no balloon.
- The result from another app comes in a card with that app's glyph and color, and opens in it.
- Before deleting, sending or spending, Finch asks. The card shows what will be done.

## Performance

The apps are entirely in Rust and each one must take less than 100 MB. [ph] It is still to be defined whether that is disk, memory or both.

- Draw only what is visible. Lists and mosaics are virtualized.
- Thumbnails have the size at which they appear. Do not load the whole photo for a card.
- Embed only Sora weights 400 and 600, and the icons in SVG.
- Do not use an effect that depends on a custom shader or on blur. Everything in this book is done with rectangles, round corners, text, outer shadow and images.

## Do's and Don'ts

| Do | Don't |
|---|---|
| Use `accent/text` for colored text on the panel | Put text in yellow #FFC100 on white |
| Change color through cells | Dissolve, glow or use a gradient |
| Count the radius from the inside out | Put radius 16 on a button because it is large |
| Leave the photo without a frame | Outline or shadow the card |
| Write "Move to Trash" | Write "Are you sure?" |
| Show the same action in the menu and on the keyboard | Hide an action only in hover |
| Keep the size while loading | Spin a circle in the middle of the screen |
| Use the glyph as the checkbox mark | Use a check mark or invent another symbol |
| Leave the panel neutral | Paint the panel light blue |
| Use the shared component and change the app mode | Copy the component and adjust it in the app |

## Checklist

Answer "yes" to everything before delivering a screen.

1. Do all colors, radii, spacing and timing come from tokens?
2. Is there no gradient, blur or cell in an in-between color? Does opacity appear only on text, icons, tooltips, shadows and disabled components?
3. Are the radii 24, 16, 12, 8 or 4, and do neighboring curves add up?
4. Is there at most one primary button per panel?
5. Does the screen work in all four apps, in light and dark?
6. Does text have 4.5:1 and do shapes have 3:1?
7. Can you do everything with the keyboard alone, and does focus show?
8. Does every icon without a label have a tooltip and an accessible name?
9. Do the empty, loading, error and disabled states exist?
10. Does the screen work at widths of 344, 560, 800, 1120 and 1440?
11. With "Reduce motion", does nothing move and nothing get lost?
12. At rest, does the screen request no new frames?

## Where things are

- When you swap the icon of an instance in Figma, the color goes back to the default. Reconnect the color to the variable of the place: `chrome/text` on the chrome, `app/on-accent` on the plate and on the primary button, `accent/text` on the active one.
- Base of the interface: a Figma file. It is the file that counts for rules, components, icons and motions. Pages: Comece aqui, Regras · livro completo, Regras · resumo visual, Regras · movimento, Regras · ícones, Peças · todos os apps, Peças · Weaver.
- Magpie and Weaver screens: a Figma file. Use only the pages whose names start with "Telas". The rules and components pages of that file receive no more changes.
- `tokens.json`, next to this file, in the [DTCG 2025.10](https://www.w3.org/community/reports/design-tokens/CG-FINAL-format-20251028/) format.
- This file follows the [DESIGN.md](https://github.com/google-labs-code/design.md) format, which is why some headings have the names the format sets.
