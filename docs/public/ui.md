The interface components and the mosaic. This package doesn't read any database or disk: the app hands it the data.

# Get started

`init` sets up the app's fonts, shortcuts, and colors. Call it once, before you open the window. Colors come from the `Brand`, and components never hard-code a color.

```no_run
use gpui::App;
use rookery_tokens::{Brand, ColorMode};
use rookery_ui::{Glyph, init, set_glyph, set_color_mode};

fn open(cx: &mut App) {
    init(cx, Brand::NEUTRAL, ColorMode::Light).expect("the fonts come with the package");
    set_glyph(
        cx,
        Glyph::new([0b10001, 0b01010, 0b00100, 0b01010, 0b10001]),
    );
    set_color_mode(cx, ColorMode::Dark);
}
```

# Light and dark

`init` takes a fixed mode. To follow macOS, choose `Appearance::System` before you open the window, and call `follow_system` in each window the app opens:

```no_run
use gpui::{App, AppContext, Context, IntoElement, Render, Window, WindowOptions};
use rookery_tokens::{Brand, ColorMode};
use rookery_ui::{
    Appearance, Stage, SegmentedControl, follow_system, init, set_appearance,
};

const APPEARANCES: [(&str, Appearance); 3] = [
    ("System", Appearance::System),
    ("Light", Appearance::Light),
    ("Dark", Appearance::Dark),
];

struct Screen {
    appearance: usize,
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let choose = cx.processor(|screen: &mut Self, chosen: usize, _, cx| {
            screen.appearance = chosen;
            set_appearance(cx, APPEARANCES[chosen].1);
            cx.notify();
        });
        APPEARANCES
            .into_iter()
            .fold(SegmentedControl::new("theme", "Theme", self.appearance), |theme, (name, _)| {
                theme.option(name)
            })
            .on_choose(choose)
    }
}

fn open(appearance: usize, cx: &mut App) {
    init(cx, Brand::NEUTRAL, ColorMode::Light).expect("the fonts come with the package");
    set_appearance(cx, APPEARANCES[appearance].1);
    cx.open_window(WindowOptions::default(), move |window, cx| {
        follow_system(window, cx);
        let screen = cx.new(|_| Screen { appearance });
        cx.new(|cx| Stage::new(screen, window, cx))
    })
    .detach();
}
```

- **No flash:** calling `set_appearance` before `open_window` makes the window appear in the right mode from the start.
- **Right away:** when macOS switches, the app switches too, without restarting. If the app is in front and the screen is inside a `Stage`, the change plays the Nightfall motion. Behind another app, the color changes at once.
- **The person's choice:** `Appearance::Light` and `Appearance::Dark` last until the next choice, even if macOS switches. After the first `set_appearance`, `set_color_mode` does the same with a `ColorMode`. Rookery doesn't store the choice: save it in the app and pass it again at launch.
- **Without `follow_system`:** the app opens in the macOS mode and doesn't change again. In a fixed mode, the call does nothing, so you can always leave it in.
- **What belongs to macOS:** after `set_appearance`, the window border and the open and save panels follow the app's mode.
- **More contrast:** with "Increase contrast" on in macOS, weak text and thin borders become darker, or lighter in the dark mode, and the panels get an outline. It needs nothing from the app: with `follow_system`, turning the setting on or off changes a window that is already open. `set_contrast`, with `Contrast::Standard` or `Contrast::Increased`, fixes the choice.
- **An app that already followed macOS on its own:** with `observe_window_appearance` and `set_color_mode`, it keeps working. To move to `Appearance`, remove that code and add the two calls from the example. Don't use both together: the `set_color_mode` in the old code would count as the person's choice, and the app would stay in the current mode.

# Text size

⌘+ and ⌘− make everything on the screen larger or smaller, from 100% to 200%, and ⌘0 goes back to 100%, as in a browser. The text, the controls, the icons, and the space between them grow together. The keys come with `init`, and the screen has to be inside a `Stage`.

Rookery applies the size and tells the app about it. The app keeps it:

```no_run
use gpui::{App, IntoElement};
use rookery_ui::{SegmentedControl, TextSize, on_text_size, set_text_size, text_size};

fn follow_text_size(kept: Option<u16>, save: impl Fn(u16) + 'static, cx: &mut App) {
    if let Some(percent) = kept {
        set_text_size(cx, TextSize::from_percent(percent));
    }
    on_text_size(cx, move |size, _| save(size.percent())).detach();
}

fn text_size_setting(cx: &App) -> impl IntoElement {
    let current = text_size(cx);
    let chosen = TextSize::ALL.iter().position(|size| *size == current);
    TextSize::ALL
        .into_iter()
        .fold(
            SegmentedControl::new("text-size", "Text size", chosen.unwrap_or_default()),
            |sizes, size| sizes.option(format!("{}%", size.percent())),
        )
        .on_choose(|chosen, _, cx| set_text_size(cx, TextSize::ALL[chosen]))
}
```

- **At launch:** call `follow_text_size` after `init` and before `open_window`, so that the window appears in the right size from the start.
- **The sizes:** `TextSize::ALL` has the five, and `TextSize::STANDARD` is 100%. `from_percent` takes the closest one, so a number kept by another version of the app still works.
- **The choice** applies to every window of the app. `on_text_size` runs when the size changes, by the keys or by `set_text_size`, and not when it stays the same.
- **The measures of the app** follow when they use `scaled`, explained in the next part. A `px` stays the same at every size.
- **The window** counts as narrower: at 200%, one 1440 wide arranges itself as one of 720. `WindowFrame` and `Breakpoint::of` already do that.
- **Photos** in the `Mosaic` grow up to the widest column, of 320 points, and the item at the top stays in place.
- **An open image** takes these keys for itself: with the focus on an `ImageViewer` that shows one, they change its zoom. Everywhere else, they change the size of the text.
- **In the macOS menu,** use `actions::LargerText`, `actions::SmallerText`, and `actions::StandardText`.

# Two ways to use components

- **Simple component:** you create it on every render and pass it the state. The app keeps the value and changes it when the component says so. These are `Button`, `IconButton`, `Switch`, `SettingRow`, `Checkbox`, `SegmentedControl`, `Tabs`, `Slider`, `Meter`, `ColorSwatch`, `Palette`, `TagChip`, `NavItem`, `PropertyRow`, `Breadcrumbs`, `ProgressBar`, `ScrollBar`, `PlaceholderCard`, `ItemCard`, `DropArea`, `EmptyState`, `WindowFrame`, `Plate`, `Backdrop`, `Branch`, `AnimatedList`, `Label`, `Divider`, `GroupTitle`, and `FloatingSurface`.
- **Component that remembers:** you create it once with `cx.new` and keep the `Entity`. It reports through events. These are `TextField`, `SuggestField`, `TextArea`, `NumberField`, `SearchBox`, `Select`, `PopupMenu`, `Dialog`, `Modal`, `Notices`, `Preview`, `ImageViewer`, `Stage`, and `Mosaic`.

A component's callback runs outside your view. To change the view from inside it, use one of these, depending on what the callback receives:

| The callback receives | Example | Use |
| :- | :- | :- |
| A reference, the window, and the context | `on_click`, `on_drop`, `on_receive` | `cx.listener(\|screen, event, window, cx\| ...)` |
| A value, the window, and the context | `on_toggle`, `on_change` | `cx.processor(\|screen, value, window, cx\| ...)` |
| Only the window and the context | `offer`, `on_collapse`, `on_remove` | `cx.weak_entity()` first, and `screen.update(cx, ...)` inside |

Every component that responds to an action has a role and a name for the screen reader, takes part in the Tab order, and shows the focus ring when focus arrives from the keyboard. A disabled component asks for the reason, which appears in its tooltip.

`theme`, from the `ThemeExt` trait, gives you the colors of the current mode in any `App` or `Context`, and `to_hsla` converts a `Color` for the screen. Use them when the app draws something of its own without hard-coding a color.

`scaled` does the same for the measures. It turns a number, such as `space::S8`, into a length that keeps its proportion to the components, which all use it: `div().p(scaled(space::S12))`. Give the measures of your own screens with it instead of `px`:

- **What a component takes** as a number without a unit, such as the `gap` of an `AnimatedList`, already follows. `Modal` takes the length, so pass `scaled(640.0)`.
- **Drawing by hand,** `scaled(8.0).to_pixels(window.rem_size())` gives the pixels.
- **What comes from the window,** such as the point of a click or the bounds of an element, is already in pixels. Use it as it is.

# Buttons and choices

```no_run
use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window, div};
use rookery_ui::{
    Button, IconButton, SwitchState, Emphasis, State, Icon, SettingRow, SegmentedControl,
};

struct Settings {
    sound: SwitchState,
    view: usize,
    favorite: State,
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .child(
                Button::new("import", "Import")
                    .emphasis(Emphasis::Primary)
                    .icon(Icon::Import)
                    .on_click(|_, _, _| {}),
            )
            .child(Button::new("export", "Export").disabled("Select an item first"))
            .child(
                IconButton::new("favorite", Icon::Star, "Favorite")
                    .shortcut("⌘D")
                    .state(self.favorite),
            )
            .child(
                SettingRow::new("sound", "Sound on import", self.sound)
                    .help("Plays when the import finishes.")
                    .on_toggle(cx.processor(|settings, new_state, _, cx| {
                        settings.sound = new_state;
                        cx.notify();
                    })),
            )
            .child(
                SegmentedControl::new("view", "View", self.view)
                    .option_with_icon(Icon::Mosaic, "Mosaic")
                    .option_with_icon(Icon::List, "List")
                    .on_choose(cx.processor(|settings, chosen, _, cx| {
                        settings.view = chosen;
                        cx.notify();
                    })),
            )
    }
}
```

`SegmentedControl` takes each `option`, and `Tabs` takes each `tab`. Both are a single Tab stop, and the arrow keys change the choice. `Switch` is the switch on its own, and `Checkbox` is the box with three states (empty, partial, and checked), which reports through `on_toggle`. `SwitchState::toggled` and `CheckState::next` give the value after a click.

| To change | Function |
| :- | :- |
| Large or regular button | `Button::size` |
| Filled icon, for a state that's on | `Icon::filled` |
| Explanation shown when the pointer rests on something of the app's | `Tooltip::on_hover`, with `Tooltip::delay` set to `tooltip_show_delay` |
| A tag the person can remove | `TagChip::on_remove` |
| The path to the current folder | `Breadcrumbs::ancestor`, once for each folder |

`Slider` follows the hand, with no animation. `step` sets how much it moves at a time, `describe` writes the value for the tooltip and the screen reader, and `on_change` reports during the drag. The arrow keys move one step, ten with Shift, and Home and End go to the ends. `Meter` has five cells and works for ratings and similarity: with `on_change`, clicks, arrow keys, and number keys change the value; without it, the meter only shows it.

```no_run
use gpui::{IntoElement, ParentElement, div};
use rookery_tokens::Color;
use rookery_ui::{ColorSwatch, Slider, Meter, Palette};

fn details(columns: f32, rating: u8) -> impl IntoElement {
    div()
        .child(
            Slider::new("columns", "Thumbnail size", columns, 120.0..=320.0)
                .step(10.0)
                .describe(|points| format!("{points:.0} points"))
                .on_change(|value, _, _| println!("{value}")),
        )
        .child(Meter::new("rating", "Rating", rating).on_change(|value, _, _| println!("{value}")))
        .child(Palette::new("palette", [Color::hex(0x3A5F8A), Color::hex(0xE8D5B0)]))
        .child(ColorSwatch::new("background", Color::hex(0x3A5F8A)))
}
```

Clicking a color in the `Palette` or on the `ColorSwatch` copies its code.

# Text

`TextField` handles the cursor, selection with the mouse and keyboard, accented characters through composition, copy, cut, paste, undo, and redo. Pasted text with several lines becomes a single line. The name of a `TextField` is for the screen reader and isn't shown: write the label next to it, or use `placeholder`. `set_text` doesn't send `Changed`. The error from `show_error` stays until the app passes `None`.

```no_run
use gpui::{AppContext, Context, Entity, Window};
use rookery_ui::{SearchBox, TextField, NumberField, TextFieldEvent, SearchBoxMode, Searched, Select};

struct Form {
    name: Entity<TextField>,
    columns: Entity<NumberField>,
    search: Entity<SearchBox>,
    order: Entity<Select>,
}

impl Form {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| TextField::new("Name", cx).placeholder("Folder name", cx));
        cx.subscribe(&name, |_, name, event, cx| {
            if matches!(event, TextFieldEvent::Confirmed) && name.read(cx).text(cx).is_empty() {
                name.update(cx, |name, cx| {
                    name.show_error(Some("Enter a name.".into()), cx);
                });
            }
        })
        .detach();
        let search = cx.new(|cx| SearchBox::new("Search the library", cx));
        cx.subscribe(&search, |_, _, searched: &Searched, _| match searched.mode {
            SearchBoxMode::Text => println!("words: {}", searched.text),
            SearchBoxMode::Smart => println!("meaning: {}", searched.text),
        })
        .detach();
        Self {
            name,
            columns: cx.new(|cx| NumberField::new("Columns", 4, 1..=9, window, cx)),
            search,
            order: cx.new(|cx| Select::new("Sort by", ["Name", "Date"], cx)),
        }
    }
}
```

`NumberField` reports with `NumberChanged`, and `Select` reports with `Chosen`.

| To change or read | Function |
| :- | :- |
| The field's text | `TextField::with_text` when you create it, `set_text` afterward |
| Everything selected, ready to type over | `select_all` |
| The number | `number`, `set_number` |
| The option of the select | `chosen`, `choose` |
| Turn off and give the reason | `disable`, `enable` |

`TextArea` is the field with several lines, with the same functions as `TextField`. Return starts a new line, ⌘Return confirms, and the arrow keys move up and down the lines on screen. It grows with the text between the minimum and maximum of `rows`; past that, it scrolls.

`SuggestField` is a `TextField` with a list below it. The person types without losing the cursor, and can choose something that already exists or confirm new text. Use it when there are too many options for a `Select`, such as cities or subjects.

```no_run
use std::sync::Arc;

use gpui::{AppContext, Context, Entity, Window};
use rookery_ui::{SuggestField, SuggestFieldEvent, SuggestionQuery, Suggestion};

struct City {
    key: u32,
    name: String,
    visits: u64,
}

struct Itinerary {
    destination: Entity<SuggestField<u32>>,
    cities: Arc<[City]>,
}

impl Itinerary {
    fn new(cities: Arc<[City]>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let destination = cx.new(|cx| SuggestField::new("Destination", window, cx));
        cx.subscribe(&destination, |itinerary, _, event, cx| match event {
            SuggestFieldEvent::Changed(query) => itinerary.look_up(query.clone(), cx),
            SuggestFieldEvent::Chosen(key) => println!("city {key}"),
            SuggestFieldEvent::Confirmed(name) => itinerary.add(name),
        })
        .detach();
        Self { destination, cities }
    }

    fn add(&self, name: &str) {
        let is_same = |city: &&City| city.name.to_lowercase() == name.trim().to_lowercase();
        match self.cities.iter().find(is_same) {
            Some(city) => println!("city {}", city.key),
            None => println!("new city: {name}"),
        }
    }

    fn look_up(&mut self, query: SuggestionQuery, cx: &mut Context<Self>) {
        let (cities, wanted) = (self.cities.clone(), query.clone());
        let search = cx.background_spawn(async move { matching(&cities, wanted.text()) });
        cx.spawn(async move |itinerary, cx| {
            let found = search.await;
            itinerary.update(cx, |itinerary, cx| {
                itinerary
                    .destination
                    .update(cx, |destination, cx| destination.suggest(&query, found, cx));
            })
        })
        .detach();
    }
}

fn matching(cities: &[City], text: &str) -> Vec<Suggestion<u32>> {
    let text = text.trim().to_lowercase();
    cities
        .iter()
        .filter(|city| !text.is_empty() && city.name.to_lowercase().starts_with(&text))
        .map(|city| Suggestion::new(city.key, city.name.clone()).number(city.visits))
        .collect()
}
```

- **Answer every `Changed`,** even when you find nothing. Until the answer arrives, the list shows the previous options. An empty list closes it.
- **Late answer:** return the options with the `SuggestionQuery` you received. The component rejects on its own the answer to old text, and any answer that arrives after Esc.
- **Order:** the list shows the options in the order you give them, eight at a time, or fewer in a short window. It opens below the field, or above when there is more room there, and never covers the field.
- **Key:** it's your identifier for the option, and it comes back in `Chosen`. If the list changes while the person is choosing, the highlight and the click stay on the same option.
- **After choosing,** the option's name stays in the field. To collect several, call `set_text("")` when you receive `Chosen`, and show the chosen ones in an `AnimatedList` of `TagChip`.
- **Keyboard:** ↑ and ↓ move through the list, Return chooses, and Esc closes only the list. With no option highlighted, Return confirms the typed text.
- **Return after choosing** reports nothing, because the text in the field is still the option. It counts as new text again when the person changes it, or when the app calls `set_text`.
- **Before creating something in `Confirmed`,** look for the same name in what already exists, as `add` does in the example. The person can type the whole name of an option without choosing it.

`Label` is text that can't be edited. `truncated` cuts off the end when it doesn't fit, `truncated_middle` keeps the end of the name, `silent` hides the text from the screen reader, for a label that the component next to it already says, `color` changes the color, as in `color(cx.theme().text.weak)`, and `id` helps when two identical texts sit side by side.

The text `SearchBox` reports on every letter. The smart one waits for the person to stop typing. The button that switches between the two always shows: without the model installed, treat both modes as text.

The ⌘F shortcut works only if the screen responds to the `actions::Find` action with `SearchBox::focus`. A shortcut goes to whatever has focus. For it to work as soon as the app opens, create a `cx.focus_handle()`, attach it to the root of the screen with `track_focus`, and give it focus when you open the window, as in the `example.md` guide.

# What floats

```no_run
use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Window, div};
use rookery_ui::{
    Notice, Notices, Button, IconButton, MenuAnchor, Dialog, MenuEntry, Icon, MenuCommand, PopupMenu,
    Intent, DialogAnswer,
};

struct Toolbar {
    menu: Entity<PopupMenu>,
    delete: Entity<Dialog>,
    notices: Entity<Notices>,
}

impl Toolbar {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let delete = cx.new(|cx| {
            Dialog::new("Delete 3 items?", "You can’t undo this.", "Delete", cx)
                .intent(Intent::Destructive)
        });
        cx.subscribe_in(&delete, window, |toolbar, _, answer, window, cx| {
            if matches!(answer, DialogAnswer::Confirmed) {
                let notice = Notice::new("3 items deleted.").offer("Undo", |_, _| {});
                toolbar
                    .notices
                    .update(cx, |notices, cx| notices.show(notice, window, cx));
            }
        })
        .detach();
        let ask = delete.clone();
        let entries: [MenuEntry; 3] = [
            MenuCommand::new("Move to")
                .submenu([MenuCommand::new("Trips").on_choose(|_, _| {}).into()])
                .into(),
            MenuEntry::Divider,
            MenuCommand::new("Delete")
                .icon(Icon::Trash)
                .intent(Intent::Destructive)
                .on_choose(move |window, cx| {
                    ask.update(cx, |dialog, cx| dialog.open(window, cx));
                })
                .into(),
        ];
        Self {
            menu: cx.new(|cx| PopupMenu::new("Item actions", entries, cx)),
            delete,
            notices: cx.new(Notices::new),
        }
    }
}

impl Render for Toolbar {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let trigger = IconButton::new("more", Icon::Options, "More actions")
            .on_click(PopupMenu::toggler(&self.menu));
        div()
            .child(MenuAnchor::new(trigger, &self.menu))
            .child(self.delete.clone())
            .child(self.notices.clone())
    }
}
```

- **Menu:** `checked` adds the checkmark, and `set_entries` changes the list. The arrow keys move, Return chooses, the first letter jumps to the item, and Esc closes one level at a time. `PopupMenu::open_at` opens at a point, for right-click. When the menu closes, `is_open` already returns `false`, focus comes back, and the action runs at once; only the picture takes a third of a second to dissolve, without receiving clicks or keys. So keep the `Entity<PopupMenu>` on screen at all times, not only while `is_open` is true.
- **Dialog:** it holds focus while it's open and gives it back when it closes. With `Intent::Destructive`, it starts on Cancel, and Return in a field doesn't confirm. `Dialog::content` takes a field.
- **A question that changes:** the text of a `Dialog` doesn't change after you create it. For "Delete 3 items?" with the right number, create the dialog at the moment you ask.
- **Modal:** for anything that isn't a question, such as a search or a window to choose images. See the next part.
- **Undo in a notice:** call the opposite function with the same items, as the `example.md` guide shows. Undoing "the last change" may undo another one, made later.
- **Notice:** a regular one goes away after 5 seconds, and one that offers an action, after 10. The time stops while the pointer is over it or focus is inside it. `Notice::progress` stays until the app replaces it or calls `close`. The screen reader reads each notice once, with the name of the action it offers. For progress, it reads only the first step. `Notice::error` interrupts whatever is being spoken.

# Your own content over the window

`Dialog` asks a question. `Modal` opens any view of yours over the window, with the width you give it:

```no_run
use gpui::{
    AppContext, Context, Entity, Focusable, IntoElement, ParentElement, Render, Styled, Window, div,
};
use rookery_ui::{Button, Modal, ModalClosed, SearchBox, scaled};

struct Finder {
    search: Entity<SearchBox>,
}

impl Render for Finder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.search.clone())
    }
}

struct Screen {
    find: Entity<Modal>,
}

impl Screen {
    fn new(cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| SearchBox::new("Search everything", cx));
        let first = search.focus_handle(cx);
        let finder = cx.new(|_| Finder { search });
        let find = cx.new(|cx| {
            Modal::new("Search", scaled(640.0), finder, cx)
                .height(scaled(400.0))
                .first_focus(&first)
        });
        cx.subscribe(&find, |_, _, _: &ModalClosed, _| println!("closed"))
            .detach();
        Self { find }
    }
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = cx.listener(|screen, _, window, cx| {
            screen.find.update(cx, |modal, cx| modal.open(window, cx));
        });
        div()
            .child(Button::new("find", "Search").on_click(open))
            .child(self.find.clone())
    }
}
```

- **The name** isn't drawn. The screen reader says it.
- **The size** is the outside one, with 16 of padding on each side. Without `height`, the modal is as tall as the content. In a window that is too small, it shrinks, so content that can grow needs its own scrolling.
- **Focus** starts on `first_focus`, stays inside while the modal is open, and goes back to where it was. If the element with the focus goes away, such as a result that leaves the list when it's chosen, the focus goes to the modal, and the keys still don't reach what is behind it. The same goes for the content of a `Dialog`.
- **Closing:** Esc, a click outside, or `Modal::close`, which you call when the person chooses something. All three report `ModalClosed`. Esc goes first to what is inside: it closes an open list, or clears the search, before it closes the modal.
- **Keys of the app** still reach the elements around the modal. Put it outside the element that listens to them.

# Built-in keys

`init` binds these keys. Each one arrives as an action from the `actions` module at whatever has focus and, if nothing responds, travels up to the root of the screen. To handle one in your app, use `on_action` on an element that has the focus inside it.

| Action | Key | What already responds |
| :- | :- | :- |
| `Close` | Esc | `PopupMenu`, `Dialog`, `Modal`, `Preview`, `Select`, `SearchBox`, the `WindowFrame` with something over it, `SuggestField` with the list open, and `Mosaic` with items selected |
| `Find` | ⌘F | Nothing: the app calls `SearchBox::focus` |
| `FocusNext`, `FocusPrevious` | Tab, Shift-Tab | Rookery, which moves focus to the next or previous component |
| `Confirm` | Return in `TextField`, ⌘Return in `TextArea` | The field, which reports `TextFieldEvent::Confirmed`, and the `Dialog` around it. In `SuggestField`, the event is `SuggestFieldEvent::Confirmed`, unless the text is the option just chosen; with an option highlighted, Return only chooses the option, and the `Dialog` doesn't confirm |
| `OpenItemMenu` | Shift-F10 or Control-Return in the mosaic | `Mosaic` with an item selected, which reports `MosaicEvent::MenuRequested` |
| `LargerText`, `SmallerText`, `StandardText` | ⌘+, ⌘−, ⌘0 | `ImageViewer` with an image open, which changes the zoom, and Rookery everywhere else, which changes the size of the text |
| `SelectAll` | ⌘A in a field or in the mosaic | The field or the mosaic |
| `CopyText`, `CutText`, `PasteText` | ⌘C, ⌘X, ⌘V in a field | The field |
| `Undo`, `Redo` | ⌘Z, Shift-⌘Z in a field | The field |

Outside a field, the keys in the last three rows are free for the app to bind to its own actions, except ⌘A in the mosaic.

## Your own keys

A key can already mean something else where the focus is: ⌫ deletes a letter in a field, and ⌘V pastes text there. Two rules keep your key from taking it away:

- **Bind the key with a context,** not with `None`. A binding with `None` counts as much as the most specific one, and wins over the field because the app registers it later. With a context, the key only works inside the element with that `key_context`, and what is further inside, such as a field, wins.
- **Listen in the element that wraps only the content,** with the menu, the dialog, and the preview outside it. A key that nobody uses in the dialog goes up to the root of the screen. If the root listens to the action, the key acts on the items behind the dialog.

Here, ⌫ only works in the list, and ⌘V in the whole content, except in the field. With the question open, neither of them reaches the photos:

```rust,ignore
use std::sync::Arc;

use gpui::{
    App, AppContext, Context, Entity, InteractiveElement, IntoElement, KeyBinding, ParentElement,
    Render, Styled, Window, actions, div,
};
use rookery::tokens::space;
use rookery::ui::{Dialog, DialogAnswer, Intent, Mosaic, TextField, TileSource, scaled};

actions!(photos, [DeletePhotos, PastePhoto]);

const CONTENT: &str = "PhotosContent";
const LIST: &str = "PhotosList";

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("backspace", DeletePhotos, Some(LIST)),
        KeyBinding::new("cmd-v", PastePhoto, Some(CONTENT)),
    ]);
}

pub struct Screen {
    pub title: Entity<TextField>,
    pub mosaic: Entity<Mosaic>,
    pub question: Entity<Dialog>,
    pub deleted: usize,
    pub pasted: usize,
}

impl Screen {
    pub fn new(source: Arc<dyn TileSource>, cx: &mut Context<Self>) -> Self {
        let question = cx.new(|cx| {
            Dialog::new("Delete the photos?", "They go to Trash.", "Delete", cx)
                .intent(Intent::Destructive)
        });
        cx.subscribe(&question, |screen, _, answer, _| {
            screen.deleted += usize::from(*answer == DialogAnswer::Confirmed);
        })
        .detach();
        Self {
            title: cx.new(|cx| TextField::new("Title", cx)),
            mosaic: cx.new(|cx| Mosaic::new(source, cx)),
            question,
            deleted: 0,
            pasted: 0,
        }
    }

    fn delete(&mut self, _: &DeletePhotos, window: &mut Window, cx: &mut Context<Self>) {
        self.question
            .update(cx, |question, cx| question.open(window, cx));
    }

    fn paste(&mut self, _: &PastePhoto, _: &mut Window, _: &mut Context<Self>) {
        self.pasted += 1;
    }
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = div()
            .key_context(LIST)
            .on_action(cx.listener(Self::delete))
            .flex_1()
            .min_h_0()
            .child(self.mosaic.clone());
        let content = div()
            .key_context(CONTENT)
            .on_action(cx.listener(Self::paste))
            .size_full()
            .flex()
            .flex_col()
            .gap(scaled(space::S8))
            .child(self.title.clone())
            .child(list);
        div()
            .relative()
            .size_full()
            .child(content)
            .child(self.question.clone())
    }
}
```

The tests in `rookery/tests/keys/main.rs` press these keys in the field, in the list, and with the question open.

- **⌘ with a letter that no field uses,** such as ⌘Q, can keep `None`, because it has no other meaning on the screen.
- **In the macOS menu,** the item takes the key of the action, and the key then works in the whole window. The menu prefers a binding without a context, but if every binding of the action has one, it takes the first anyway. So keep an action whose key has no ⌘ out of the menu, or give the menu item an action of its own.

# Window frame

```no_run
use gpui::{IntoElement, div};
use rookery_ui::{
    IconButton, State, Icon, NavItem, WindowFrame, Host, Plate, Overlay, PropertyRow,
};

fn window(over: Overlay) -> impl IntoElement {
    let plate = Plate::new("example")
        .action(IconButton::new("new", Icon::Plus, "New").on(Host::Plate));
    WindowFrame::new(plate, div())
        .in_sidebar(
            NavItem::new("all", Icon::Library, "All")
                .count("300")
                .state(State::Active)
                .on_receive(|items, _, _| println!("{} items", items.selection().len())),
        )
        .inspector(PropertyRow::new("format", "Format", "PNG"))
        .overlay(over)
        .on_collapse(|_, _| {})
}
```

`action` puts the plate's buttons at the bottom, on the name's line. `in_corner` puts one in the top corner, on the line of the three window buttons, which is where the button that collapses the sidebar goes. In a compact window, the plate has a single line, and the corner button sits at the end of it.

When the sidebar collapses, the plate goes with it, and the button disappears too. While the plate isn't showing, show the same button in the tools. What it changes depends on the width: in a narrow or compact window, `overlay`; in the others, `sidebar_column`.

```no_run
use gpui::{Context, IntoElement, Render, Window, div};
use rookery_ui::{
    IconButton, ColumnState, Icon, NavItem, WindowFrame, Host, Plate, Overlay, Breakpoint,
};

#[derive(Default)]
struct Screen {
    sidebar: ColumnState,
    overlay: Overlay,
}

impl Screen {
    fn plate_is_visible(&self, breakpoint: Breakpoint) -> bool {
        match breakpoint {
            Breakpoint::Compact => true,
            Breakpoint::Narrow => self.overlay == Overlay::Sidebar,
            Breakpoint::Medium | Breakpoint::Wide => self.sidebar == ColumnState::Open,
        }
    }

    fn toggle_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match Breakpoint::of(window) {
            Breakpoint::Compact | Breakpoint::Narrow => {
                self.overlay = match self.overlay {
                    Overlay::Sidebar => Overlay::Nothing,
                    Overlay::Nothing | Overlay::Inspector => Overlay::Sidebar,
                };
            }
            Breakpoint::Medium | Breakpoint::Wide => {
                self.sidebar = match self.sidebar {
                    ColumnState::Open => ColumnState::Collapsed,
                    ColumnState::Collapsed => ColumnState::Open,
                };
            }
        }
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.overlay = Overlay::Nothing;
        cx.notify();
    }
}

impl Render for Screen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = Breakpoint::of(window);
        let button = IconButton::new("sidebar", Icon::Sidebar, "Sidebar")
            .on_click(cx.listener(|screen, _, window, cx| screen.toggle_sidebar(window, cx)));
        let plate = Plate::new("example");
        let frame = if self.plate_is_visible(breakpoint) {
            WindowFrame::new(plate.in_corner(button.on(Host::Plate)), div())
        } else {
            WindowFrame::new(plate, div()).tool(button)
        };
        let screen = cx.weak_entity();
        frame
            .in_sidebar(NavItem::new("all", Icon::Library, "All"))
            .sidebar_column(self.sidebar)
            .overlay(self.overlay)
            .on_collapse(move |_, cx| {
                let _screen_may_be_gone = screen.update(cx, |screen, cx| screen.close(cx));
            })
    }
}
```

With the sidebar or the inspector over the panel, the frame takes care of the keyboard: focus goes inside it when it opens, Esc calls `on_collapse`, and then focus returns to the same control, even when that is the button that moved. If that control is gone, nothing has the focus, and Tab starts at the first one: the frame never gives the focus to another control. A control that your app draws, instead of a Rookery component, gets the focus back only if it keeps the same `FocusHandle` when it moves. If your app moves the focus itself while it opens or closes the sidebar, the frame leaves it there. When a column of a wide window closes, the focus that was in it is lost, as in any part that leaves the screen: the `example.md` guide shows what to do.

The frame leaves room for the three window buttons, and they sit on top of the plate. For that, the title bar has to be transparent. With `WindowOptions::default()`, the macOS title bar appears and leaves a gap:

```no_run
use gpui::{TitlebarOptions, WindowOptions, point, px};

fn window_options() -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("example".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(16.0), px(15.0))),
        }),
        ..WindowOptions::default()
    }
}
```

With a button in the plate's corner, use 19 instead of 15: the middle of the window buttons lines up with the middle of that button.

`sidebar_column` and `inspector_column` take a `ColumnState`, open or collapsed, so that a button in the app can hide the column in a wide window. The edge of the panel slides to its new place. `Branch` holds the folders inside another one: with the `Fold` open, they come down below the folder, and with it closed, they disappear.

`in_sidebar` and `tool` add up: call them once for each component. `inspector` keeps only the last call: put everything together in a `div`. `tool` puts the search and the buttons at the top of the panel, and `level` indents one folder inside another. There are two indents: from the third level on, folders line up with those of the second.

The frame paints its own background, and the window is dragged by the `Plate`. It arranges itself by the width of the window. Below 1120, the inspector goes away. Below 800, the sidebar does too. Below 560, the plate moves to the top. What went away comes back over the panel with `overlay`, which takes `Overlay::Sidebar`, `Overlay::Inspector`, or `Overlay::Nothing`, and Esc or a click outside calls `on_collapse`. `Breakpoint::of` looks at the window and returns `Compact`, `Narrow`, `Medium`, or `Wide`. With a larger text, these widths grow in the same proportion.

# Mosaic

The mosaic asks for images through a `TileSource`. Reading happens off the thread that draws the screen, and only the images on screen and those nearby stay in memory: half a screen on the side the person is scrolling toward, and much less on the other. When scrolling stops, what remains are the images on screen and a third of a screen on each side.

```no_run
use std::sync::Arc;

use gpui::{AppContext, Context, Entity, SharedString};
use rookery_tokens::Color;
use rookery_ui::{TileSource, MosaicEvent, Mosaic, Tile};

struct Photos;

impl TileSource for Photos {
    fn total(&self) -> usize {
        300
    }

    fn tile(&self, _index: usize) -> Tile {
        Tile {
            width: 4.0,
            height: 3.0,
            color: Color::hex(0x3A5F8A),
        }
    }

    fn thumbnail(&self, _index: usize) -> Option<Vec<u8>> {
        None
    }

    fn name(&self, index: usize) -> String {
        format!("Photo {}", index + 1)
    }
}

struct Library {
    mosaic: Entity<Mosaic>,
}

impl Library {
    fn new(cx: &mut Context<Self>) -> Self {
        let mosaic = cx.new(|cx| Mosaic::new(Arc::new(Photos), cx));
        cx.subscribe(&mosaic, |_, mosaic, event, cx| match event {
            MosaicEvent::SelectionChanged => {
                println!("{} selected", mosaic.read(cx).selection().len());
            }
            MosaicEvent::Opened(index) => println!("open {index}"),
            MosaicEvent::PreviewRequested(index) => println!("preview of {index}"),
            MosaicEvent::MenuRequested(_) => println!("item menu"),
        })
        .detach();
        Self { mosaic }
    }
}
```

- **Select:** click, ⌘ adds or removes, Shift extends, ⌘A selects everything, and Esc clears. Right-click selects the photo under the pointer before it reports `MenuRequested`, unless the photo is already among the selected ones: then the menu applies to all of them. Dragging from a gap draws a rectangle that selects everything it touches, and dragging past the edge scrolls the screen. `Selection` stores ranges, so selecting 100,000 items costs little.
- **Keyboard:** the mosaic is a single Tab stop. The arrow keys move, Home and End go to the ends, Return opens, and Space asks for the preview, once each time the key is pressed. With no item selected, the two do nothing: the focus ring goes around the whole mosaic, the screen reader reads "Items", and the first arrow key selects an item. A double-click also opens. Shift-F10 or Control-Return asks for the menu of the selected items: `MenuRequested` comes as with the right button, with the point below the photo, and an item that was off the screen comes back to it.
- **Drag:** inside the app, the receiver handles `DraggedItems`, like `NavItem::on_receive`, and `DraggedItems::selection` gives the items, also inside `Mosaic::update`. If the list changes during the drag, it gives what is selected in the new list: after `set_source`, `rearrange`, `remove`, or `highlight_matches`, call `set_selection` with the new positions, or the drop takes nothing. To drop on another app, `Mosaic::drag_files` gives the paths, with the same care.
- **View:** `set_view` takes a `ViewMode`. `Mosaic` keeps the aspect ratio of each photo, `Grid` puts them all in equal tiles, and `List` gives each item a row. In the grid, the photo isn't distorted: whatever goes past the tile is cropped, with the center showing. Switching keeps the selection and the scroll point. A selected item that is on the screen stays on the screen; with several, it is the last one chosen, or the first one on the screen when that one is out of sight. Going back to the previous view, without scrolling in between, returns to exactly the same place. To remember the view of each folder, store what `view` returns with `set_data`: "Data for each app", in the `store.md` guide, has the example. `show_captions` takes a `Captions`, `Visible` or `Hidden`, and puts the name and `TileSource::format` below each photo. Pinching and `set_column_width` change the thumbnail size, and `column_width` gives the current one.
- **Badge:** `TileSource::badge` writes on top of the photo what the person needs to know before opening it, such as "3D" or the length of a video. The screen reader reads the badge after the name. In the list, it doesn't appear.
- **Item without an image:** `TileSource::icon` gives the `Icon` that appears in the middle of the tile when `thumbnail` answers `None`, such as `Icon::Audio` for a sound. It uses the colors of the theme, and not the color of the `Tile`. While the thumbnail is being read, the tile has only its color. Without an icon, it stays that way. The example is below.
- **Actions:** `with_actions` puts buttons in the corner of the photo, as the example below shows.
- **Live card:** `with_live_cards` puts content that moves in the place of the photo under the pointer, such as a video or a 3D model. The example is below.
- **Data in the list:** `show_columns` takes the columns the app chose, in order. `TileSource::data` gives the text of each one, by the column's position. The example is below.
- **Change with motion:** `rearrange` takes the new list and a function that says where each item was; the cards slide into place. `remove` takes the deleted items and the list without them: the photos dissolve and the neighbors close the gap. `highlight_matches` serves smart search: it covers what doesn't match in gray and only then rearranges. In all three, the new list takes effect right away, and a click hits the right item during the motion. `rearrange` and `remove` keep the scroll position, and `highlight_matches` goes back to the top. Called right after `set_view`, before the next draw, `rearrange` and `remove` keep the item that is at the top, or its closest neighbor if it left.
- **Wait:** `show_waiting` shows empty cards in place until the next `set_source`, and the message appears after five seconds.
- **Open:** `photo` returns the `Photo` of an item that's on screen, with its place in `origin`, for `Preview` and for `fly_to`. After you change the list, it answers again only when the screen redraws: to use the `Photo` of an item that's about to leave, ask for it first.
- **Change what appears:** `set_source` takes the list in an `Arc`, the window, and the context, shows the new list, clears the selection, and keeps the scroll position. When you change folders, also call `scroll_to(0.0)`. `rearrange`, `remove`, and `highlight_matches` also clear the selection, and all four report `SelectionChanged`. To start before you have anything to show, create the mosaic with a `TileSource` whose total is zero and call `show_waiting`. To keep the selection, build the `Selection` with the new positions and pass it to `set_selection`.
- **Position:** `reveal` brings an item onto the screen, and does nothing if it's already in sight. It also works right after the view or the list changes, or with the mosaic off the screen: it counts on the next draw, unless there is a `scroll_to` or another list first. `scroll_offset`, `max_scroll`, and `scroll_to` work with the position in points at 100%, and they also count right after a change. Between `reveal` and `scroll_to`, the last one called wins.
- **Columns:** `set_column_width` changes the minimum width, from 120 to 320. It is the width at 100%: with a larger text, the columns are wider on the screen, up to 320, and `column_width` stays the same.
- **Name:** the screen reader reads `TileSource::name`. Without it, it reads the position of the item.

The actions of an item appear when the pointer is over it or, from the keyboard, on the item in focus. The mosaic calls the function again on every render, so the button shows the current state. The function receives the position of the item in the list, and the position changes when the list changes. That's why the example keeps the number of each photo and uses the position only to find it:

```no_run
use std::collections::HashSet;
use std::sync::Arc;

use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div};
use rookery_ui::{
    TileSource, IconButton, State, MosaicEvent, Icon, MenuCommand, PopupMenu, Mosaic,
};

struct Album {
    menu: Entity<PopupMenu>,
    mosaic: Entity<Mosaic>,
}

impl Album {
    fn new(
        photos: Arc<dyn TileSource>,
        numbers: Entity<Vec<u32>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let favorites = cx.new(|_| HashSet::new());
        let target = cx.new(|_| Vec::new());
        let to_delete = target.clone();
        let delete = MenuCommand::new("Delete").on_choose(move |_, cx| {
            println!("delete photos {:?}", to_delete.read(cx));
        });
        let menu = cx.new(|cx| PopupMenu::new("Item actions", [delete.into()], cx));
        let (marked, options) = (favorites.clone(), menu.clone());
        let (listed, clicked) = (numbers.clone(), target.clone());
        let mosaic = cx.new(|cx| {
            Mosaic::new(photos, cx).with_actions(move |index, cx| {
                let Some(photo) = listed.read(cx).get(index).copied() else {
                    return Vec::new();
                };
                let state = if marked.read(cx).contains(&photo) {
                    State::Active
                } else {
                    State::Normal
                };
                let (marked, options, clicked) = (marked.clone(), options.clone(), clicked.clone());
                vec![
                    IconButton::new("favorite", Icon::Star, "Favorite")
                        .state(state)
                        .on_click(move |_, _, cx| {
                            marked.update(cx, |marked, cx| {
                                if !marked.remove(&photo) {
                                    marked.insert(photo);
                                }
                                cx.notify();
                            });
                        }),
                    IconButton::new("more", Icon::Options, "More actions").on_click(
                        move |click, window, cx| {
                            let point = click.position();
                            clicked.update(cx, |target, _| *target = vec![photo]);
                            options.update(cx, |menu, cx| menu.open_at(point, window, cx));
                        },
                    ),
                ]
            })
        });
        cx.observe(&favorites, |album, _, cx| {
            album.mosaic.update(cx, |_, cx| cx.notify());
        })
        .detach();
        cx.subscribe_in(&mosaic, window, move |album, mosaic, event, window, cx| {
            if let MosaicEvent::MenuRequested(point) = event {
                let numbers = numbers.read(cx);
                let selected = mosaic.read(cx).selection().indices();
                let selected = selected.filter_map(|index| numbers.get(index).copied());
                let selected = selected.collect();
                target.update(cx, |target, _| *target = selected);
                album
                    .menu
                    .update(cx, |menu, cx| menu.open_at(*point, window, cx));
            }
        })
        .detach();
        Self { menu, mosaic }
    }
}

impl Render for Album {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(self.mosaic.clone())
            .child(self.menu.clone())
    }
}
```

- Clicking an action doesn't select or open the item. If it opens a menu, tell the menu which item it is, as "More actions" does. The selection may be a different one.
- The second click of a double-click counts only for the item of the first. Someone who double-clicks "Delete" doesn't delete the item that took its place.
- When you change the list, change the numbers too. A click that started on the old list does nothing on the new one.
- Tab moves from the item to its actions, and Shift-Tab goes back. When the menu or dialog that the action opened closes, the keyboard focus returns to the action. If the item is gone, it returns to the mosaic.
- Actions disappear while scrolling and don't appear in the list. Put everything they do in the right-click menu.
- The right-click menu also opens from the keyboard, with Shift-F10 or Control-Return, and in the list too. No extra code is needed: it is the same `MenuRequested`.
- When an action changes something the button shows, tell the mosaic with `cx.notify()`, so that it draws again.
- Two or three buttons fit. If there isn't enough width, they move down below the badge.

To bring the card under the pointer to life, give the mosaic a view for that item, or `None` if the item only has its image:

```no_run
use std::sync::Arc;

use gpui::{
    AnyView, App, AppContext, Context, Entity, IntoElement, Render, Styled, Window, canvas, fill,
};
use rookery_tokens::{Color, neutral};
use rookery_ui::{LiveCard, Mosaic, TileSource, to_hsla};

struct Blink {
    colors: [Color; 2],
    turn: usize,
}

impl Render for Blink {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.request_animation_frame();
        self.turn += 1;
        let color = self.colors[self.turn / 30 % 2];
        canvas(
            |_, _, _| {},
            move |area, _, window, _| window.paint_quad(fill(area, to_hsla(color))),
        )
        .size_full()
    }
}

fn blinking(index: usize, card: LiveCard, cx: &mut App) -> Option<AnyView> {
    if index % 2 == 1 {
        return None;
    }
    let blink = cx.new(|_| Blink {
        colors: [neutral::N300, neutral::N700],
        turn: 0,
    });
    card.ready(cx);
    Some(blink.into())
}

fn album(photos: Arc<dyn TileSource>, cx: &mut App) -> Entity<Mosaic> {
    cx.new(|cx| Mosaic::new(photos, cx).with_live_cards(blinking))
}
```

- **When it is asked for:** the pointer has to rest on the card for 0.2 s, so crossing the mosaic asks for nothing. There is one live card at a time. The list keeps the image, and so does "Reduce motion".
- **Ready:** the image stays until you call `LiveCard::ready`. Content that has to load keeps the `LiveCard` and calls it when the first frame is there. Until then, the content is already laid out and painted at its place, but nothing of it shows, so it can find out its size and load. If it fails, don't call `ready`: the image stays.
- **When it leaves:** the mosaic drops the view as soon as the pointer leaves, the list scrolls, the item is dragged or opened, or the list changes. Don't keep the view somewhere else, or its memory doesn't leave with it. After scrolling, the card comes alive again when the pointer moves.
- **Clicks and keys** stay with the item: selecting, dragging, opening, and the menu work as on the image. Listeners on the elements of the content, such as `on_click` and `on_hover`, never run. To follow the pointer, use `window.on_mouse_event` with a `MouseMoveEvent` inside a `canvas`, and check whether the point is in its area.
- **Only to look at:** don't give the content a Tab stop, a role, or a name. Tab would stop inside the mosaic, and the screen reader already reads the item.
- **Shape:** the content gets the size of the photo, and the mosaic rounds its corners with the color of the panel. The badge, the actions, and the selection stay on top.

To show an icon for the items without an image:

```
use rookery_tokens::Color;
use rookery_ui::{Icon, Tile, TileSource};

enum File {
    Photo { path: &'static str },
    Sound,
    Unknown,
}

struct Files(Vec<File>);

impl TileSource for Files {
    fn total(&self) -> usize {
        self.0.len()
    }

    fn tile(&self, _index: usize) -> Tile {
        Tile {
            width: 1.0,
            height: 1.0,
            color: Color::hex(0x3A5F8A),
        }
    }

    fn thumbnail(&self, index: usize) -> Option<Vec<u8>> {
        match self.0.get(index)? {
            File::Photo { path } => std::fs::read(path).ok(),
            File::Sound | File::Unknown => None,
        }
    }

    fn icon(&self, index: usize) -> Option<Icon> {
        Some(match self.0.get(index)? {
            File::Photo { .. } => Icon::Image,
            File::Sound => Icon::Audio,
            File::Unknown => Icon::Note,
        })
    }
}

let files = Files(vec![File::Photo { path: "heron.jpg" }, File::Sound, File::Unknown]);
assert_eq!(files.icon(1), Some(Icon::Audio));
assert_eq!(files.icon(2), Some(Icon::Note));
```

The photo has an icon too: it appears if the file can't be read.

To make the list show the items' data in columns:

```no_run
use std::sync::Arc;

use gpui::Context;
use rookery_tokens::Color;
use rookery_ui::{TileSource, ListColumn, Mosaic, Tile, ViewMode};

struct Photos {
    sizes: Vec<u64>,
}

impl TileSource for Photos {
    fn total(&self) -> usize {
        self.sizes.len()
    }

    fn tile(&self, _index: usize) -> Tile {
        Tile {
            width: 4.0,
            height: 3.0,
            color: Color::hex(0x3A5F8A),
        }
    }

    fn thumbnail(&self, _index: usize) -> Option<Vec<u8>> {
        None
    }

    fn data(&self, index: usize, column: usize) -> String {
        match column {
            0 => "PNG".to_owned(),
            1 => file_size(self.sizes[index]),
            2 => "4032 × 3024".to_owned(),
            _ => String::new(),
        }
    }
}

fn file_size(bytes: u64) -> String {
    match bytes {
        0..1_000 => format!("{bytes} B"),
        1_000..1_000_000 => format!("{} KB", bytes / 1_000),
        1_000_000..1_000_000_000 => format!("{:.1} MB", bytes as f64 / 1e6),
        _ => format!("{:.1} GB", bytes as f64 / 1e9),
    }
}

fn list(sizes: Vec<u64>, cx: &mut Context<Mosaic>) -> Mosaic {
    let mut mosaic = Mosaic::new(Arc::new(Photos { sizes }), cx);
    mosaic.show_columns(
        [
            ListColumn::new("Format", 56.0),
            ListColumn::new("Size", 72.0).number(),
            ListColumn::new("Dimensions", 88.0).number(),
        ],
        cx,
    );
    mosaic.set_view(ViewMode::List, cx);
    mosaic
}
```

- The name column always comes first and takes the remaining width. The others have the width you ask for, in points.
- `number` aligns the text to the right, to compare sizes and dimensions.
- When not all of them fit, the last ones go first. Put the most important ones at the start.
- The screen reader reads the column name before each value. An empty value isn't read. A column that didn't fit is read.
- `data` runs on every render, once for each visible cell. With a screen reader on, it also runs for the columns that didn't fit. Have the text ready beforehand, without reading the disk there.
- The library gives the file sizes of the whole list along with the names: `find_with_names`, and then `Names::bytes`. The example keeps only the sizes. An app can keep the `Names` in their place.
- With columns, `TileSource::format` doesn't appear on its own. Without them, the list shows the name and the format.

A `Selection` is created with `none`, `only`, or `from_range`, changes with `add_range` and `remove`, and is read with `len`, `contains`, `indices`, and `ranges`.

`TileLayout::compute` arranges the tiles in columns without opening a window, and `in_range` says what appears between two heights. They're useful for testing and for building another list with the same layout.

# Zoomable image

`Preview` shows a photo over the screen and closes. `ImageViewer` sits inside the screen, fills the space the app gives it, and is for looking up close: it shows the whole image and zooms in until each of its pixels takes up one pixel on the screen, without blurring.

```no_run
use std::path::PathBuf;

use gpui::{App, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div};
use rookery_ui::{
    Attached, Button, ImagePoint, ImageViewer, NumberedMark, Photo, State, ViewerEvent,
    scaled,
};

struct Notes {
    list: Vec<(ImagePoint, &'static str)>,
    open: Option<usize>,
}

impl Notes {
    fn toggle(&mut self, index: usize, cx: &mut Context<Self>) {
        self.open = (self.open != Some(index)).then_some(index);
        cx.notify();
    }
}

fn marks(notes: &Entity<Notes>, cx: &App) -> Vec<Attached> {
    let Notes { list, open } = notes.read(cx);
    list.iter()
        .enumerate()
        .map(|(index, (point, text))| {
            let notes = notes.clone();
            let mark = NumberedMark::new(("note", index), index + 1, *text)
                .state(State::from(*open == Some(index)))
                .on_click(move |_, _, cx| notes.update(cx, |notes, cx| notes.toggle(index, cx)));
            Attached::new(*point, mark)
        })
        .collect()
}

struct OpenPhoto {
    viewer: Entity<ImageViewer>,
    notes: Entity<Notes>,
    annotating: bool,
}

impl OpenPhoto {
    fn new(photo: Photo, path: PathBuf, cx: &mut Context<Self>) -> Self {
        let notes = cx.new(|_| Notes {
            list: vec![(ImagePoint { x: 0.5, y: 0.25 }, "The beak is blue")],
            open: None,
        });
        let attached = notes.clone();
        let viewer = cx.new(|cx| {
            let mut viewer = ImageViewer::new(cx).attach(move |cx| marks(&attached, cx));
            let load = move || Some(rookery_preview::open(&path, u32::MAX).ok()?.image);
            viewer.show(photo, load, cx);
            viewer
        });
        cx.observe(&viewer, |_, _, cx| cx.notify()).detach();
        cx.observe(&notes, |open_photo, _, cx| {
            open_photo.viewer.update(cx, |_, cx| cx.notify());
        })
        .detach();
        cx.subscribe(&viewer, |open_photo, _, event, cx| match event {
            ViewerEvent::Clicked(point) => {
                if std::mem::take(&mut open_photo.annotating) {
                    open_photo.notes.update(cx, |notes, cx| {
                        notes.list.push((*point, "New note"));
                        cx.notify();
                    });
                }
            }
            ViewerEvent::FailedToOpen => println!("the image didn’t open"),
        })
        .detach();
        Self {
            viewer,
            notes,
            annotating: false,
        }
    }
}

impl Render for OpenPhoto {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let annotate = Button::new("annotate", "Annotate")
            .on_click(cx.listener(|open_photo, _, _, _| open_photo.annotating = true));
        let notes = self.notes.read(cx);
        let text = notes.open.map(|index| notes.list[index].1);
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(annotate)
            .child(div().w(scaled(96.0)).child(ImageViewer::zoom_slider(&self.viewer, cx)))
            .child(div().flex_1().min_h_0().child(self.viewer.clone()))
            .children(text)
    }
}
```

To open a photo from the mosaic in `ImageViewer`, give it the item's `Photo` and the focus, and return the focus when you close it:

```no_run
use std::path::PathBuf;

use gpui::{
    AppContext, Context, Entity, Focusable, InteractiveElement, IntoElement, ParentElement, Render,
    Styled, Window, div,
};
use rookery_tokens::space;
use rookery_ui::{MosaicEvent, Mosaic, ImageViewer, actions, scaled};

struct Album {
    mosaic: Entity<Mosaic>,
    viewer: Entity<ImageViewer>,
    files: Vec<PathBuf>,
    is_open: bool,
}

impl Album {
    fn new(
        mosaic: Entity<Mosaic>,
        files: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.subscribe_in(&mosaic, window, |album, _, event, window, cx| {
            if let MosaicEvent::Opened(index) = event {
                album.open(*index, window, cx);
            }
        })
        .detach();
        Self {
            mosaic,
            viewer: cx.new(ImageViewer::new),
            files,
            is_open: false,
        }
    }

    fn open(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(photo) = self.mosaic.read(cx).photo(index) else {
            return;
        };
        let Some(file) = self.files.get(index).cloned() else {
            return;
        };
        let load = move || Some(rookery_preview::open(&file, u32::MAX).ok()?.image);
        self.viewer
            .update(cx, |viewer, cx| viewer.show(photo, load, cx));
        self.viewer.focus_handle(cx).focus(window, cx);
        self.is_open = true;
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.viewer.update(cx, |viewer, cx| viewer.clear(cx));
        self.mosaic.focus_handle(cx).focus(window, cx);
        self.is_open = false;
        cx.notify();
    }
}

impl Render for Album {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.is_open {
            return div().size_full().child(self.mosaic.clone());
        }
        div()
            .size_full()
            .p(scaled(space::S16))
            .on_action(cx.listener(|album, _: &actions::Close, window, cx| album.close(window, cx)))
            .child(self.viewer.clone())
    }
}
```

- **Open:** `show` takes the `Photo`, which appears right away, and a function that opens the image. The `Photo` can come from `Mosaic::photo`, with the thumbnail. The function runs off the thread that draws the screen, so it can read the disk. The viewer reads one image at a time. Someone who moves quickly through several waits only for the one that was already being read, and the ones in between are skipped. Don't wait for the network inside the function: until it returns, no other image opens.
- **Rotated photo:** the camera saves the photo lying on its side and records the rotation in the file. `rookery_preview::open` already returns the image upright. `image::open` ignores the rotation.
- **Actual size:** it's the size of the image the function returns. A reduced copy looks blurry up close, and the viewer has no way to warn about it. With `u32::MAX` as the side, `rookery_preview::open` returns every photo at full size, HEIC and RAW included. With a smaller side, the photos that macOS opens come out reduced to it.
- **Memory:** the function runs again when zoom asks for more detail than the whole screen was showing. With the whole image on screen, the viewer keeps only a reduced copy. Up close, it also keeps the opened image: 3 bytes per pixel, or 4 if it has transparency or was opened by macOS, such as HEIC. A JPEG of 24 million pixels takes 72 MB while the zoom is active, and a HEIC takes 96 MB. Either one leaves memory two seconds after the zoom stops needing it.
- **Size:** the image is drawn in blocks, and only those that show go to the graphics card. An image larger than the card's limit, 16,384 pixels on a side, works the same.
- **Zoom:** `zoom` returns 1 at actual size, and `None` while the image hasn't opened. It goes from the whole image up to four times actual size. An image smaller than the space appears enlarged until it fits, even past four times, and its smallest zoom is actual size. `set_zoom` changes it around the center, `fit` goes back to the start, and `ImageViewer::zoom_slider` builds a `Slider` already connected to the viewer. For the slider to follow a pinch, observe the viewer, as in the example.
- **Mouse and trackpad:** pinching, and ⌘ with scrolling, zoom in where the pointer is. Scrolling and dragging move the image. A double-click switches between the whole image and actual size.
- **Keyboard:** `+` and `-` change the zoom, `0` goes to actual size, and `9` shows the whole image, with or without ⌘. With ⌘, they act on the image only while it has the focus: elsewhere, ⌘+, ⌘−, and ⌘0 change the size of the text. The arrow keys move the image, and with Shift they move it farther. When the image fits on screen, the viewer doesn't use the arrow keys: they reach the app, which can move to the next one.
- **Attach to a point:** `attach` takes the function that returns what goes on top of the image, each component with an `ImagePoint`. The point goes from 0 to 1 across the width and the height, so it holds at any zoom and for any copy of the image. The component stays centered on that point, doesn't change size, and is drawn in the same frame as the image. Give it a name for the screen reader. When what's attached changes, tell the viewer with `cx.notify()`.
- **Numbered mark:** `NumberedMark` is the mark to attach. It takes an id, the number, and a name for the screen reader, and reports the click. Give it `State::Active` while what it opens is on the screen: it swaps its two colors, and the screen reader says it is expanded. The square is 20 points, and the click counts 4 points around it. Two digits fit in the square, and from three on the mark gets wider, with the same height. If its color is close to white or black, it gets a thin edge, so that it does not disappear into the image. Tab follows the order of the list `attach` returns, so return the marks in the order of the numbers.
- **Find the point:** `ViewerEvent::Clicked` carries the point of the click. The first click of a double-click sends it too, because the viewer doesn't wait to see whether another one is coming. If the click creates something, ask for the intent first, like the Annotate button in the example. `on_image` takes a place in the window and returns the point of the image, or `None` outside it. `on_screen` does the opposite.
- **Replace and close:** another `show` replaces the image and goes back to the whole one. `clear` empties the viewer and frees the memory. If the file changes on disk, call `show` again.
- **Margin:** inside the panel of the `WindowFrame`, leave 16 around it, as in the example. Against the edge, the viewer leaves tips showing in the bottom corners, because the panel is rounder than it is.
- **Background:** the corners are rounded with the color of the panel. If the viewer sits on another color, say which one with `with_background(|theme| theme.background.inset)`.

`ThumbnailRow` shows the neighbors of the open photo in a row, from the same `TileSource` as the mosaic. Put it below the `ImageViewer`:

```no_run
use std::path::PathBuf;
use std::sync::Arc;

use gpui::{
    AppContext, Bounds, Context, Entity, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Render, Styled, Window, div,
};
use rookery_tokens::space;
use rookery_ui::{Chosen, ImageViewer, Photo, ThumbnailRow, TileSource, scaled};

struct OpenItem {
    source: Arc<dyn TileSource>,
    files: Vec<PathBuf>,
    viewer: Entity<ImageViewer>,
    row: Entity<ThumbnailRow>,
}

impl OpenItem {
    fn new(
        source: Arc<dyn TileSource>,
        files: Vec<PathBuf>,
        index: usize,
        cx: &mut Context<Self>,
    ) -> Self {
        let row = cx.new(|cx| ThumbnailRow::new(source.clone(), index, cx));
        cx.subscribe(&row, |item, _, Chosen(index), cx| item.show(*index, cx))
            .detach();
        let mut item = Self {
            source,
            files,
            viewer: cx.new(ImageViewer::new),
            row,
        };
        item.show(index, cx);
        item
    }

    fn show(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(file) = self.files.get(index).cloned() else {
            return;
        };
        let tile = self.source.tile(index);
        let photo = Photo::new(
            self.source.name(index),
            tile.color,
            Bounds::default(),
            tile.height / tile.width,
        );
        let load = move || Some(rookery_preview::open(&file, u32::MAX).ok()?.image);
        self.viewer
            .update(cx, |viewer, cx| viewer.show(photo, load, cx));
        self.row.update(cx, |row, cx| row.set_current(index, cx));
    }

    fn press_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let current = self.row.read(cx).current();
        match event.keystroke.key.as_str() {
            "left" => self.show(current.saturating_sub(1), cx),
            "right" => self.show(current + 1, cx),
            _ => {}
        }
    }
}

impl Render for OpenItem {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(scaled(space::S8))
            .flex()
            .flex_col()
            .gap(scaled(space::S8))
            .on_key_down(cx.listener(Self::press_key))
            .child(div().flex_1().min_h_0().child(self.viewer.clone()))
            .child(self.row.clone())
    }
}
```

- **What it shows:** as many photos as fit in the width, all of the same size, with the current one in the middle, except at the ends of the list. None is cut. `set_current` moves the row, and `set_source` changes the list.
- **Change the list without a blink:** `set_source` reads every image again, and the places show plain colors for a moment. When most items are still there, such as after deleting one, call `rearrange` with the new list, the new current position, and a function that says where each item was, as in the mosaic. The images already open stay.
- **Choosing:** a click reports `Chosen` with the position, and nothing else changes. The app shows the photo and calls `set_current`.
- **Keyboard:** the row isn't a stop for Tab, and doesn't use any key. The arrows go on to the app, which moves the row with `set_current`.
- **Memory:** only the thumbnails on screen, and half as many on each side, stay in memory. While one is being read, its place shows the color of the photo. An item without an image shows its `TileSource::icon`.
- **Room for the ring:** leave at least 4 points on each side of the row, because the ring of the current photo goes around it.

# Scrolling and waiting

`ScrollBar` sits on top of the content and disappears when scrolling stops, unless macOS asks to always show it. `from_handle` follows a GPUI `ScrollHandle`. For a scroll of your own, `new` takes the `ScrollMetrics`, and `on_scroll` says where to go. Put the bar in an element with `relative`.

`PlaceholderCard` holds the place of what hasn't arrived yet, at the final height. It appears only after half a second, breathes along with its neighbors, and, after five seconds, shows the message from `describe`.

# Incoming files

```no_run
use gpui::{IntoElement, ParentElement};
use rookery_ui::{DropArea, Button, Icon, EmptyState};

fn empty() -> impl IntoElement {
    DropArea::new("drop", "Drop files")
        .on_drop(|paths, _, _| println!("{} files", paths.len()))
        .child(
            EmptyState::new(Icon::Import, "Nothing here yet", "Drop a file.")
                .action(Button::new("choose", "Choose folder")),
        )
}
```

What comes with ⌘V is in `read_clipboard`. It gives the same `ClipboardItem` as GPUI's `read_from_clipboard`, plus the image that came together with a text, which GPUI leaves out. The image comes before the text. It reads on the thread that draws, because macOS ends the program when two threads read the same clipboard. The screen waits about 2 ms for an image of 1 MB, 6 for one of 20, and 15 for one of 60. Call it once for each ⌘V, never while drawing, and open, shrink, or save the image on another thread. The `example.md` guide shows how to add it to the library.

`ItemCard` shows an item outside the mosaic, with name, format, badge, and actions. One click selects, two call `on_open`, and the actions appear with the pointer or with focus.

# Motion

Each component already comes with its motion: the button responds to the pointer in cells, the switch slides, and the menu opens from the button and dissolves back into it. The app doesn't turn anything on. The command runs at the moment of the click, and the motion comes after.

`set_motion`, called after `init`, says who decides: `Motion::System`, which is the default, follows the "Reduce motion" setting of macOS; `Full` and `Reduced` always apply. When reduced, everything changes at once and nothing is lost. With no motion in progress, no new frame is requested.

| Motion | How the app takes part |
| :- | :- |
| Arrival | Put the photo in `PhotoReveal::new` with `LoadState::Loading` and change to `LoadState::Ready` when it arrives. `order` makes the cards open one after another, and `radius` matches the frame |
| Sparkle | `IconButton::sparkle`, on the favorite star |
| Warning | `show_error`, on `TextField` and `Select` |
| Nest | `DropArea::accept` refuses a file that the app doesn't open: the border doesn't change and the pointer says so |
| Unfold | `FloatingSurface::unfold`, on a surface of the app's. The others already open on their own |
| Wing and Branch | `WindowFrame::sidebar_column`, `WindowFrame::inspector_column`, and `Branch` |
| Unravel | `Mosaic::remove`. For tags, rows, and blocks, put each one in an `AnimatedList` with `child`: whatever leaves the list dissolves, and the neighbors close the gap. `gap` is the distance between them |
| Formation and Sniff | `Mosaic::set_view`, `Mosaic::rearrange`, and `Mosaic::highlight_matches` |
| Dive | `Preview::open` with a `Photo`. `with_image` or `set_image` puts the full photo in place of the thumbnail, `is_open` says whether it's on screen, and `PreviewClosed` reports when the person closes it |
| Migration | `fly_to` carries the cells of the photo to the `NavItem` with the same identifier. Its count changes only when they land |
| Nightfall | `set_color_mode`, with the screen inside a `Stage` |
| Glyph flight | `set_brand`, which changes the colors and the glyph of the `Plate` |

## The stage

`Stage` is the root of the window. It draws the old theme and the new one at the same time while the front passes, along with the cells that fly over everything. Without it, the theme changes at once and the folder only lights up. With a screen reader on, the theme also changes at once. Every background of the app that follows the theme uses `Backdrop`, not a fixed color.

```no_run
use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div};
use rookery_tokens::{ColorMode, radius};
use rookery_ui::{
    Backdrop, ThemeExt, PreviewClosed, Mosaic, Stage, Preview, fly_to, set_color_mode,
};

struct Screen {
    mosaic: Entity<Mosaic>,
    preview: Entity<Preview>,
}

impl Screen {
    fn new(mosaic: Entity<Mosaic>, cx: &mut Context<Self>) -> Self {
        let preview = cx.new(Preview::new);
        cx.subscribe(&preview, |_, _, _: &PreviewClosed, _| println!("closed")).detach();
        Self { mosaic, preview }
    }

    fn open(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(photo) = self.mosaic.read(cx).photo(index) {
            self.preview.update(cx, |preview, cx| preview.open(photo, window, cx));
        }
    }

    fn move_to_trips(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(photo) = self.mosaic.read(cx).photo(index) {
            fly_to(photo.origin(), "trips", [photo.color(); 3], window, cx);
        }
    }
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .child(Backdrop::new(|theme| theme.background.panel).radius(radius::PANEL))
            .child(self.mosaic.clone())
            .child(self.preview.clone())
    }
}

fn root(screen: Entity<Screen>, window: &mut Window, cx: &mut Context<Stage>) -> Stage {
    if cx.theme().mode == ColorMode::Light {
        set_color_mode(cx, ColorMode::Dark);
    }
    Stage::new(screen, window, cx)
}
```

## Motion-only components

| Component | What it does |
| :- | :- |
| `Weave` | A new block is born from threads that cross. Wrap only the new block: it animates when it appears on screen |
| `Connector` | A line connects two points of the surrounding element. `on_touch` reports when it gets there, and `color` changes the color |
| `Arc` | Four bands of color rise from the base of the window. Light mode only |
| `Reveal` | The brand's drawing appears little by little, starting from the `Side` given in `head`, with a line of text below |
| `Murmuration` | A flock flies while the image isn't ready. One at a time on screen |
| `Brood` | The children leave the place of the first one and land in columns |
| `SoundBars` | Bars that follow the volume of the sound. With `Playback::Paused`, the wave stays still, and `time` writes the time next to it |
| `TypingDots` | Three pieces hop while a reply hasn't started |

```no_run
use gpui::{IntoElement, ParentElement, Styled, div, point, px};
use rookery_tokens::neutral;
use rookery_ui::{LoadState, SoundBars, Fold, Axis, AnimatedList, Connector, Murmuration, Branch, Playback, Weave, TypingDots};

fn examples(volumes: Vec<f32>) -> impl IntoElement {
    let tags = ["blue", "birds"].into_iter().fold(
        AnimatedList::new("tags", Axis::Horizontal),
        |row, name| row.child(name, neutral::N100, div().child(name)),
    );
    div()
        .relative()
        .child(tags)
        .child(Branch::new("folders", Fold::Open).child(div().child("Pantanal")))
        .child(Weave::new("block", div().child("Write here")))
        .child(
            Connector::new("link", point(px(0.0), px(0.0)), point(px(200.0), px(80.0)))
                .on_touch(|_, _| println!("connected")),
        )
        .child(Murmuration::new("image", LoadState::Loading, "Step 9 of 12", div()))
        .child(SoundBars::new("sound", "Jay song", Playback::Playing, volumes).time("0:42"))
        .child(TypingDots::new("reply", "Thinking", [neutral::N300, neutral::N450, neutral::N700]))
}
```
