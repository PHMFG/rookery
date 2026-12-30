The names and types of `rookery::ui`, taken from the code. The `ui.md` guide explains how to use them.

In a `trait`, a function with `{ .. }` comes ready made, and the app only writes it to get a different answer. In a `struct`, `..` says that there are fields the app cannot reach.

```rust,ignore
#[derive(IntoElement)]
pub struct AnimatedList { .. }
impl AnimatedList {
    pub fn new(id: impl Into<ElementId>, axis: Axis) -> Self;
    pub fn gap(mut self, gap: f32) -> Self;
    pub fn radius(mut self, radius: f32) -> Self;
    pub fn child(mut self, key: impl Into<ElementId>, color: Color, child: impl IntoElement) -> Self;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(IntoElement)]
pub struct Arc { .. }
impl Arc {
    pub fn new(id: impl Into<ElementId>, bands: [Color; BANDS]) -> Self;
}

pub struct Attached { .. }
impl Attached {
    pub fn new(point: ImagePoint, element: impl IntoElement) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

#[derive(IntoElement)]
pub struct Backdrop { .. }
impl Backdrop {
    pub fn new(tone: fn(&Theme) -> Color) -> Self;
    pub fn radius(mut self, radius: f32) -> Self;
}

#[derive(IntoElement)]
pub struct Branch { .. }
impl Branch {
    pub fn new(id: impl Into<ElementId>, fold: Fold) -> Self;
}

#[derive(IntoElement)]
pub struct Breadcrumbs { .. }
impl Breadcrumbs {
    pub fn new(id: impl Into<ElementId>, current: impl Into<SharedString>) -> Self;
    pub fn ancestor(mut self, name: impl Into<SharedString>, go: impl Fn(&mut Window, &mut App) + 'static) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Breakpoint {
    Compact,
    Narrow,
    Medium,
    Wide,
}
impl Breakpoint {
    pub fn of(window: &Window) -> Self;
}

#[derive(IntoElement)]
pub struct Brood { .. }
impl Brood {
    pub fn new(id: impl Into<ElementId>, columns: usize) -> Self;
}

#[derive(IntoElement)]
pub struct Button { .. }
impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self;
    pub fn emphasis(mut self, emphasis: Emphasis) -> Self;
    pub fn size(mut self, size: ButtonSize) -> Self;
    pub fn icon(mut self, icon: Icon) -> Self;
    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self;
    pub fn focus(mut self, focus: &FocusHandle) -> Self;
    pub fn on_click(mut self, action: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonSize {
    Medium,
    Large,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Captions {
    #[default]
    Hidden,
    Visible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckState {
    Empty,
    Partial,
    Checked,
}
impl CheckState {
    pub fn next(self) -> Self;
}

#[derive(IntoElement)]
pub struct Checkbox { .. }
impl Checkbox {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, check_state: CheckState) -> Self;
    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self;
    pub fn on_toggle(mut self, action: impl Fn(CheckState, &mut Window, &mut App) + 'static) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chosen(pub usize);

#[derive(IntoElement)]
pub struct ColorSwatch { .. }
impl ColorSwatch {
    pub fn new(id: impl Into<ElementId>, color: Color) -> Self;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColumnState {
    #[default]
    Open,
    Collapsed,
}
impl ColumnState {
    pub fn toggled(self) -> Self;
}

#[derive(IntoElement)]
pub struct Connector { .. }
impl Connector {
    pub fn new(id: impl Into<ElementId>, exit: Point<Pixels>, arrival: Point<Pixels>) -> Self;
    pub fn color(mut self, color: Color) -> Self;
    pub fn on_touch(mut self, action: impl Fn(&mut Window, &mut App) + 'static) -> Self;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Contrast {
    #[default]
    System,
    Standard,
    Increased,
}

pub struct Dialog { .. }
impl EventEmitter<DialogAnswer> for Dialog {}
impl Focusable for Dialog {}
impl Dialog {
    pub fn new(question: impl Into<SharedString>, phrase: impl Into<SharedString>, confirm: impl Into<SharedString>, cx: &mut Context<Self>) -> Self;
    pub fn intent(mut self, intent: Intent) -> Self;
    pub fn content(mut self, content: impl Into<AnyView>, first_field: Option<FocusHandle>) -> Self;
    pub fn is_open(&self) -> bool;
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>);
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogAnswer {
    Confirmed,
    Canceled,
}

#[derive(IntoElement)]
pub struct Divider;

#[derive(Clone, Debug)]
pub struct DraggedItems(Weak<RefCell<Selection>>);
impl DraggedItems {
    pub fn selection(&self) -> Selection;
}

#[derive(IntoElement)]
pub struct DropArea { .. }
impl DropArea {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self;
    pub fn accept(mut self, accepts: impl Fn(&[PathBuf]) -> bool + 'static) -> Self;
    pub fn on_drop(mut self, action: impl Fn(&[PathBuf], &mut Window, &mut App) + 'static) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emphasis {
    Primary,
    Secondary,
    Ghost,
}

#[derive(IntoElement)]
pub struct EmptyState { .. }
impl EmptyState {
    pub fn new(icon: Icon, title: impl Into<SharedString>, phrase: impl Into<SharedString>) -> Self;
    pub fn action(mut self, action: impl IntoElement) -> Self;
}

#[derive(IntoElement, Default)]
pub struct FloatingSurface { .. }
impl FloatingSurface {
    pub fn new() -> Self;
    pub fn unfold(mut self, id: impl Into<ElementId>) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fold {
    Open,
    Closed,
}
impl Fold {
    pub fn toggled(self) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph { .. }
impl Glyph {
    pub const TOWER: Self = Self::new([0b10101, 0b11111, 0b01110, 0b01110, 0b11111]);
    pub const fn new(rows: [u8; SIDE]) -> Self;
}

#[derive(IntoElement)]
pub struct GroupTitle { .. }
impl GroupTitle {
    pub fn new(name: impl Into<SharedString>) -> Self;
    pub fn on(mut self, on: Host) -> Self;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Host {
    #[default]
    Panel,
    Chrome,
    Plate,
}

pub enum Icon {
    OpenExternal, Action, Calendar, Help, Sliders, Enlarge, Drag, Refresh,
    Audio, Alert, Down, Sidebar, Library, LibraryFilled, Blocks, Lock,
    Search, Check, Up, Quote, Code, Connect, Gear, Chat,
    ChatFilled, Copy, Color, Undo, Right, Duplicate, Edit, Inbox,
    InboxFilled, Send, Left, Star, StarFilled, Tag, TagFilled, Export,
    Close, CloseSmall, Filter, Pin, PinFilled, Font, Grid, Image,
    Import, Info, Home, HomeFilled, Line, Link, List, Trash,
    TrashFilled, Plus, Minus, Microphone, Model, Model3d, Mosaic, Browser,
    Note, NoteFilled, Hide, Options, Sort, Stop, Folder, FolderFilled,
    SmartFolder, Pause, Person, Recent, RecentFilled, Cut, Redo, Seed,
    Meaning, Bell, BellFilled, Table, Task, Heading, Play, Show,
    Video,
    Custom(&'static [u8]),
}
impl Icon {
    pub fn filled(self) -> Self;
}

#[derive(IntoElement)]
pub struct IconButton { .. }
impl IconButton {
    pub fn new(id: impl Into<ElementId>, icon: Icon, name: impl Into<SharedString>) -> Self;
    pub fn on(mut self, on: Host) -> Self;
    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self;
    pub fn state(mut self, state: State) -> Self;
    pub fn sparkle(mut self) -> Self;
    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self;
    pub fn on_click(mut self, action: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImagePoint {
    pub x: f32,
    pub y: f32,
}

pub struct ImageViewer { .. }
impl EventEmitter<ViewerEvent> for ImageViewer {}
impl Focusable for ImageViewer {}
impl ImageViewer {
    pub fn new(cx: &mut Context<Self>) -> Self;
    pub fn with_background(mut self, tone: fn(&Theme) -> Color) -> Self;
    pub fn attach(mut self, attached: impl Fn(&mut App) -> Vec<Attached> + 'static) -> Self;
    pub fn show(&mut self, photo: Photo, open: impl Fn() -> Option<DynamicImage> + Send + Sync + 'static, cx: &mut Context<Self>);
    pub fn clear(&mut self, cx: &mut Context<Self>);
    pub fn zoom(&self) -> Option<f32>;
    pub fn set_zoom(&mut self, zoom: f32, cx: &mut Context<Self>);
    pub fn fit(&mut self, cx: &mut Context<Self>);
    pub fn on_screen(&self, point: ImagePoint) -> Option<Point<Pixels>>;
    pub fn on_image(&self, point: Point<Pixels>) -> Option<ImagePoint>;
    pub fn zoom_slider(viewer: &Entity<Self>, cx: &App) -> Slider;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Intent {
    #[default]
    Normal,
    Destructive,
}

#[derive(IntoElement)]
pub struct ItemCard { .. }
impl ItemCard {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, format: impl Into<SharedString>, photo: impl IntoElement) -> Self;
    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self;
    pub fn state(mut self, state: State) -> Self;
    pub fn action(mut self, button: impl IntoElement) -> Self;
    pub fn on_choose(mut self, action: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self;
    pub fn on_open(mut self, action: impl Fn(&mut Window, &mut App) + 'static) -> Self;
}

#[derive(IntoElement)]
pub struct Label { .. }
impl Label {
    pub fn new(content: impl Into<SharedString>, style: TypeStyle) -> Self;
    pub fn id(mut self, id: impl Into<ElementId>) -> Self;
    pub fn silent(mut self) -> Self;
    pub fn color(mut self, color: Color) -> Self;
    pub fn truncated(mut self) -> Self;
    pub fn truncated_middle(mut self) -> Self;
}

#[derive(Clone, Debug, PartialEq)]
pub struct ListColumn { .. }
impl ListColumn {
    pub fn new(name: impl Into<SharedString>, width: f32) -> Self;
    pub fn number(mut self) -> Self;
}

#[derive(Clone)]
pub struct LiveCard { .. }
impl LiveCard {
    pub fn ready(&self, cx: &mut App);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadState {
    Loading,
    Ready,
}

#[derive(IntoElement)]
pub struct MenuAnchor { .. }
impl MenuAnchor {
    pub fn new(trigger: impl IntoElement, menu: &Entity<PopupMenu>) -> Self;
}

#[derive(Clone)]
pub struct MenuCommand { .. }
impl MenuCommand {
    pub fn new(label: impl Into<SharedString>) -> Self;
    pub fn icon(mut self, icon: Icon) -> Self;
    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self;
    pub fn intent(mut self, intent: Intent) -> Self;
    pub fn checked(mut self, state: State) -> Self;
    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self;
    pub fn on_choose(mut self, action: impl Fn(&mut Window, &mut App) + 'static) -> Self;
    pub fn submenu(mut self, entries: impl IntoIterator<Item = MenuEntry>) -> Self;
}

#[derive(Clone)]
pub enum MenuEntry {
    Command(MenuCommand),
    Group(SharedString),
    Divider,
}
impl From<MenuCommand> for MenuEntry {}

#[derive(IntoElement)]
pub struct Meter { .. }
impl Meter {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, filled: u8) -> Self;
    pub fn on_change(mut self, action: impl Fn(u8, &mut Window, &mut App) + 'static) -> Self;
}

pub struct Modal { .. }
impl EventEmitter<ModalClosed> for Modal {}
impl Focusable for Modal {}
impl Modal {
    pub fn new(name: impl Into<SharedString>, width: impl Into<AbsoluteLength>, content: impl Into<AnyView>, cx: &mut Context<Self>) -> Self;
    pub fn height(mut self, height: impl Into<AbsoluteLength>) -> Self;
    pub fn first_focus(mut self, focus: &FocusHandle) -> Self;
    pub fn is_open(&self) -> bool;
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>);
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModalClosed;

impl Mosaic {
    pub fn with_actions(mut self, actions: impl Fn(usize, &mut App) -> Vec<IconButton> + 'static) -> Self;
}
impl Mosaic {
    pub fn show_columns(&mut self, columns: impl IntoIterator<Item = ListColumn>, cx: &mut Context<Self>);
}
impl Mosaic {
    pub fn with_live_cards(mut self, content: impl Fn(usize, LiveCard, &mut App) -> Option<AnyView> + 'static) -> Self;
}
pub struct Mosaic { .. }
impl EventEmitter<MosaicEvent> for Mosaic {}
impl Focusable for Mosaic {}
impl Mosaic {
    pub fn new(source: Arc<dyn TileSource>, cx: &mut Context<Self>) -> Self;
    pub fn drag_files(mut self, paths: impl Fn(&Selection, &mut App) -> Vec<PathBuf> + 'static) -> Self;
    pub fn set_column_width(&mut self, min_width: f32, cx: &mut Context<Self>);
    pub fn column_width(&self) -> f32;
    pub fn view(&self) -> ViewMode;
    pub fn set_view(&mut self, view: ViewMode, cx: &mut Context<Self>);
    pub fn show_captions(&mut self, caption: Captions, cx: &mut Context<Self>);
    pub fn show_waiting(&mut self, phrase: impl Into<SharedString>, cx: &mut Context<Self>);
    pub fn selection(&self) -> &Selection;
    pub fn set_selection(&mut self, selection: Selection, cx: &mut Context<Self>);
    pub fn reveal(&mut self, index: usize, cx: &mut Context<Self>);
    pub fn photo(&self, index: usize) -> Option<Photo>;
    pub fn count(&self) -> TileCount;
    pub fn scroll_to(&mut self, position: f64, cx: &mut Context<Self>);
}
impl Mosaic {
    pub fn scroll_offset(&self) -> f64;
    pub fn max_scroll(&self) -> f64;
}
impl Mosaic {
    pub fn set_source(&mut self, source: Arc<dyn TileSource>, window: &mut Window, cx: &mut Context<Self>);
    pub fn rearrange(&mut self, source: Arc<dyn TileSource>, where_it_was: impl Fn(usize) -> Option<usize> + 'static, cx: &mut Context<Self>);
    pub fn remove(&mut self, removed: &Selection, source: Arc<dyn TileSource>, cx: &mut Context<Self>);
    pub fn highlight_matches(&mut self, source: Arc<dyn TileSource>, where_it_was: impl Fn(usize) -> Option<usize>, cx: &mut Context<Self>);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MosaicEvent {
    SelectionChanged,
    Opened(usize),
    PreviewRequested(usize),
    MenuRequested(Point<Pixels>),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Motion {
    #[default]
    System,
    Full,
    Reduced,
}

#[derive(IntoElement)]
pub struct Murmuration { .. }
impl Murmuration {
    pub fn new(id: impl Into<ElementId>, load: LoadState, step: impl Into<SharedString>, image: impl IntoElement) -> Self;
}

#[derive(IntoElement)]
pub struct NavItem { .. }
impl NavItem {
    pub fn new(id: impl Into<ElementId>, icon: Icon, name: impl Into<SharedString>) -> Self;
    pub fn count(mut self, count: impl Into<SharedString>) -> Self;
    pub fn level(mut self, level: SidebarLevel) -> Self;
    pub fn state(mut self, state: State) -> Self;
    pub fn on_click(mut self, action: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self;
    pub fn on_drop(mut self, action: impl Fn(&[PathBuf], &mut Window, &mut App) + 'static) -> Self;
    pub fn on_receive(mut self, action: impl Fn(&DraggedItems, &mut Window, &mut App) + 'static) -> Self;
}

#[derive(Clone)]
pub struct Notice { .. }
impl Notice {
    pub fn new(phrase: impl Into<SharedString>) -> Self;
    pub fn error(phrase: impl Into<SharedString>) -> Self;
    pub fn progress(phrase: impl Into<SharedString>, fraction: f32) -> Self;
    pub fn offer(mut self, label: impl Into<SharedString>, action: impl Fn(&mut Window, &mut App) + 'static) -> Self;
}

pub struct Notices { .. }
impl Notices {
    pub fn new(cx: &mut Context<Self>) -> Self;
    pub fn is_open(&self) -> bool;
    pub fn show(&mut self, notice: Notice, window: &mut Window, cx: &mut Context<Self>);
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NumberChanged(pub i64);

pub struct NumberField { .. }
impl EventEmitter<NumberChanged> for NumberField {}
impl Focusable for NumberField {}
impl NumberField {
    pub fn new(name: impl Into<SharedString>, number: i64, limits: RangeInclusive<i64>, window: &mut Window, cx: &mut Context<Self>) -> Self;
    pub fn number(&self) -> i64;
    pub fn set_number(&mut self, number: i64, cx: &mut Context<Self>);
}

#[derive(IntoElement)]
pub struct NumberedMark { .. }
impl NumberedMark {
    pub fn new(id: impl Into<ElementId>, number: usize, name: impl Into<SharedString>) -> Self;
    pub fn state(mut self, state: State) -> Self;
    pub fn on_click(mut self, action: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Overlay {
    #[default]
    Nothing,
    Sidebar,
    Inspector,
}

#[derive(IntoElement)]
pub struct Palette { .. }
impl Palette {
    pub fn new(id: impl Into<ElementId>, colors: impl IntoIterator<Item = Color>) -> Self;
}

#[derive(Clone)]
pub struct Photo { .. }
impl Photo {
    pub fn new(name: impl Into<SharedString>, color: Color, origin: Bounds<Pixels>, height_per_width: f32) -> Self;
    pub fn with_image(mut self, image: Arc<RenderImage>) -> Self;
    pub fn origin(&self) -> Bounds<Pixels>;
    pub fn color(&self) -> Color;
}

#[derive(IntoElement)]
pub struct PhotoReveal { .. }
impl PhotoReveal {
    pub fn new(id: impl Into<ElementId>, color: Color, load: LoadState, photo: impl IntoElement) -> Self;
    pub fn order(mut self, order: usize) -> Self;
    pub fn radius(mut self, radius: f32) -> Self;
}

#[derive(IntoElement)]
pub struct PlaceholderCard { .. }
impl PlaceholderCard {
    pub fn new(id: impl Into<ElementId>, height: f32) -> Self;
    pub fn describe(mut self, phrase: impl Into<SharedString>) -> Self;
}

#[derive(IntoElement)]
pub struct Plate { .. }
impl Plate {
    pub fn new(name: impl Into<SharedString>) -> Self;
    pub fn in_corner(mut self, button: impl IntoElement) -> Self;
    pub fn action(mut self, button: impl IntoElement) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playback {
    Playing,
    Paused,
}

pub struct PopupMenu { .. }
impl Focusable for PopupMenu {}
impl PopupMenu {
    pub fn new(name: impl Into<SharedString>, entries: impl IntoIterator<Item = MenuEntry>, cx: &mut Context<Self>) -> Self;
    pub fn set_entries(&mut self, entries: impl IntoIterator<Item = MenuEntry>, cx: &mut Context<Self>);
    pub fn is_open(&self) -> bool;
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>);
    pub fn open_at(&mut self, point: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>);
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>);
    pub fn toggler(menu: &Entity<Self>) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static;
}

pub struct Preview { .. }
impl EventEmitter<PreviewClosed> for Preview {}
impl Focusable for Preview {}
impl Preview {
    pub fn new(cx: &mut Context<Self>) -> Self;
    pub fn is_open(&self) -> bool;
    pub fn open(&mut self, photo: Photo, window: &mut Window, cx: &mut Context<Self>);
    pub fn set_image(&mut self, image: Arc<RenderImage>, cx: &mut Context<Self>);
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewClosed;

#[derive(IntoElement)]
pub struct ProgressBar { .. }
impl ProgressBar {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, fraction: f32) -> Self;
}

#[derive(IntoElement)]
pub struct PropertyRow { .. }
impl PropertyRow {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, value: impl Into<SharedString>) -> Self;
}

#[derive(IntoElement)]
pub struct Reveal { .. }
impl Reveal {
    pub fn new(id: impl Into<ElementId>, drawing: impl IntoElement, phrase: impl Into<SharedString>) -> Self;
    pub fn head(mut self, side: Side) -> Self;
}

#[derive(IntoElement)]
pub struct ScrollBar { .. }
impl ScrollBar {
    pub fn new(id: impl Into<ElementId>, scroll: ScrollMetrics) -> Self;
    pub fn from_handle(id: impl Into<ElementId>, handle: &ScrollHandle) -> Self;
    pub fn on_scroll(mut self, action: impl Fn(f64, &mut Window, &mut App) + 'static) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollMetrics {
    pub position: f64,
    pub visible: f64,
    pub total: f64,
}

pub struct SearchBox { .. }
impl EventEmitter<Searched> for SearchBox {}
impl Focusable for SearchBox {}
impl SearchBox {
    pub fn new(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self;
    pub fn text<'a>(&self, cx: &'a App) -> &'a str;
    pub fn mode(&self) -> SearchBoxMode;
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchBoxMode {
    Text,
    Smart,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Searched {
    pub text: SharedString,
    pub mode: SearchBoxMode,
}

#[derive(IntoElement)]
pub struct SegmentedControl { .. }
impl SegmentedControl {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, selected: usize) -> Self;
    pub fn option(mut self, name: impl Into<SharedString>) -> Self;
    pub fn option_with_icon(mut self, icon: Icon, name: impl Into<SharedString>) -> Self;
    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self;
    pub fn on_choose(mut self, action: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self;
}

pub struct Select { .. }
impl EventEmitter<Chosen> for Select {}
impl Focusable for Select {}
impl Select {
    pub fn new(name: impl Into<SharedString>, options: impl IntoIterator<Item = impl Into<SharedString>>, cx: &mut Context<Self>) -> Self;
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self;
    pub fn chosen(&self) -> Option<usize>;
    pub fn choose(&mut self, index: Option<usize>, cx: &mut Context<Self>);
    pub fn show_error(&mut self, error: Option<SharedString>, cx: &mut Context<Self>);
    pub fn disable(&mut self, reason: impl Into<SharedString>, cx: &mut Context<Self>);
    pub fn enable(&mut self, cx: &mut Context<Self>);
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection { .. }
impl Selection {
    pub fn none() -> Self;
    pub fn only(index: usize) -> Self;
    pub fn from_range(range: Range<usize>) -> Self;
    pub fn is_empty(&self) -> bool;
    pub fn len(&self) -> usize;
    pub fn contains(&self, index: usize) -> bool;
    pub fn indices(&self) -> impl Iterator<Item = usize> + '_;
    pub fn ranges(&self) -> &[Range<usize>];
    pub fn add_range(&mut self, new: Range<usize>);
    pub fn remove(&mut self, index: usize);
}

#[derive(IntoElement)]
pub struct SettingRow { .. }
impl SettingRow {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, state: SwitchState) -> Self;
    pub fn help(mut self, help: impl Into<SharedString>) -> Self;
    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self;
    pub fn on_toggle(mut self, action: impl Fn(SwitchState, &mut Window, &mut App) + 'static) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SidebarLevel {
    #[default]
    First,
    Second,
}

#[derive(IntoElement)]
pub struct Slider { .. }
impl Slider {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, value: f32, range: RangeInclusive<f32>) -> Self;
    pub fn step(mut self, step: f32) -> Self;
    pub fn describe(mut self, describe: impl Fn(f32) -> String + 'static) -> Self;
    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self;
    pub fn on_change(mut self, action: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self;
}

#[derive(IntoElement)]
pub struct SoundBars { .. }
impl SoundBars {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, playback: Playback, volumes: impl IntoIterator<Item = f32>) -> Self;
    pub fn time(mut self, time: impl Into<SharedString>) -> Self;
}

pub struct Stage { .. }
impl Stage {
    pub fn new(content: impl Into<AnyView>, window: &Window, cx: &mut Context<Self>) -> Self;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Normal,
    Active,
}
impl From<bool> for State {}

pub struct SuggestField<C> { .. }
impl<C: Clone + PartialEq + 'static> EventEmitter<SuggestFieldEvent<C>> for SuggestField<C> {}
impl<C: 'static> Focusable for SuggestField<C> {}
impl<C: Clone + PartialEq + 'static> SuggestField<C> {
    pub fn new(name: impl Into<SharedString>, window: &mut Window, cx: &mut Context<Self>) -> Self;
    pub fn placeholder(self, placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self;
    pub fn with_text(mut self, text: &str, cx: &mut Context<Self>) -> Self;
    pub fn text<'a>(&self, cx: &'a App) -> &'a str;
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>);
    pub fn show_error(&mut self, error: Option<SharedString>, cx: &mut Context<Self>);
    pub fn disable(&mut self, reason: impl Into<SharedString>, cx: &mut Context<Self>);
    pub fn enable(&mut self, cx: &mut Context<Self>);
    pub fn suggest(&mut self, request: &SuggestionQuery, options: impl IntoIterator<Item = Suggestion<C>>, cx: &mut Context<Self>);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SuggestFieldEvent<C> {
    Changed(SuggestionQuery),
    Chosen(C),
    Confirmed(SharedString),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion<C> { .. }
impl<C> Suggestion<C> {
    pub fn new(key: C, name: impl Into<SharedString>) -> Self;
    pub fn number(mut self, number: u64) -> Self;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SuggestionQuery { .. }
impl SuggestionQuery {
    pub fn text(&self) -> &str;
}

#[derive(IntoElement)]
pub struct Switch { .. }
impl Switch {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, state: SwitchState) -> Self;
    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self;
    pub fn on_toggle(mut self, action: impl Fn(SwitchState, &mut Window, &mut App) + 'static) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchState {
    Off,
    On,
}
impl SwitchState {
    pub fn toggled(self) -> Self;
}

#[derive(IntoElement)]
pub struct Tabs { .. }
impl Tabs {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, selected: usize) -> Self;
    pub fn tab(mut self, name: impl Into<SharedString>) -> Self;
    pub fn on_choose(mut self, action: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self;
}

#[derive(IntoElement)]
pub struct TagChip { .. }
impl TagChip {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self;
    pub fn state(mut self, state: State) -> Self;
    pub fn on_click(mut self, action: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self;
    pub fn on_remove(mut self, action: impl Fn(&mut Window, &mut App) + 'static) -> Self;
}

pub struct TextArea { .. }
impl EventEmitter<TextFieldEvent> for TextArea {}
impl Focusable for TextArea {}
impl TextArea {
    pub fn new(name: impl Into<SharedString>, cx: &mut Context<Self>) -> Self;
    pub fn rows(mut self, min: usize, max: usize) -> Self;
    pub fn placeholder(self, placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self;
    pub fn with_text(self, text: &str, cx: &mut Context<Self>) -> Self;
    pub fn text<'a>(&self, cx: &'a App) -> &'a str;
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>);
    pub fn select_all(&mut self, window: &Window, cx: &mut Context<Self>);
    pub fn show_error(&mut self, error: Option<SharedString>, cx: &mut Context<Self>);
    pub fn disable(&mut self, reason: impl Into<SharedString>, cx: &mut Context<Self>);
    pub fn enable(&mut self, cx: &mut Context<Self>);
}

pub struct TextField { .. }
impl EventEmitter<TextFieldEvent> for TextField {}
impl Focusable for TextField {}
impl TextField {
    pub fn new(name: impl Into<SharedString>, cx: &mut Context<Self>) -> Self;
    pub fn placeholder(self, placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self;
    pub fn with_text(self, text: &str, cx: &mut Context<Self>) -> Self;
    pub fn text<'a>(&self, cx: &'a App) -> &'a str;
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>);
    pub fn select_all(&mut self, window: &Window, cx: &mut Context<Self>);
    pub fn show_error(&mut self, error: Option<SharedString>, cx: &mut Context<Self>);
    pub fn disable(&mut self, reason: impl Into<SharedString>, cx: &mut Context<Self>);
    pub fn enable(&mut self, cx: &mut Context<Self>);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFieldEvent {
    Changed,
    Confirmed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TextSize(u16);
impl TextSize {
    pub const STANDARD: Self = Self(100);
    pub const ALL: [Self; 5] = [Self::STANDARD, Self(125), Self(150), Self(175), Self(200)];
    pub fn from_percent(percent: u16) -> Self;
    pub fn percent(self) -> u16;
}

pub trait ThemeExt {
    fn theme(&self) -> Theme;
}

pub struct ThumbnailRow { .. }
impl EventEmitter<Chosen> for ThumbnailRow {}
impl ThumbnailRow {
    pub fn new(source: Arc<dyn TileSource>, current: usize, cx: &mut Context<Self>) -> Self;
    pub fn current(&self) -> usize;
    pub fn set_current(&mut self, current: usize, cx: &mut Context<Self>);
    pub fn set_source(&mut self, source: Arc<dyn TileSource>, current: usize, window: &mut Window, cx: &mut Context<Self>);
    pub fn rearrange(&mut self, source: Arc<dyn TileSource>, current: usize, where_it_was: impl Fn(usize) -> Option<usize>, window: &mut Window, cx: &mut Context<Self>);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub width: f32,
    pub height: f32,
    pub color: Color,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TileCount {
    pub visible: usize,
    pub visible_ready: usize,
    pub in_memory: usize,
}

#[derive(Debug)]
pub struct TileLayout { .. }
impl TileLayout {
    pub fn compute(heights_per_width: impl ExactSizeIterator<Item = f32>, width: f32, min_column: f32, gap: f32) -> Self;
    pub fn height(&self) -> f64;
    pub fn in_range(&self, range: Range<f64>) -> impl Iterator<Item = TileRect> + '_;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileRect {
    pub index: usize,
    pub x: f32,
    pub top: f64,
    pub width: f32,
    pub height: f32,
}

pub trait TileSource: Send + Sync + 'static {
    fn total(&self) -> usize;
    fn tile(&self, index: usize) -> Tile;
    fn thumbnail(&self, index: usize) -> Option<Vec<u8>>;
    fn name(&self, index: usize) -> String { .. }
    fn format(&self, _index: usize) -> String { .. }
    fn badge(&self, _index: usize) -> Option<String> { .. }
    fn data(&self, _index: usize, _column: usize) -> String { .. }
    fn icon(&self, _index: usize) -> Option<Icon> { .. }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tooltip { .. }
impl Tooltip {
    pub fn new(name: impl Into<SharedString>) -> Self;
    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self;
    pub fn on_hover(self) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static;
    pub fn delay(cx: &App) -> Duration;
}

#[derive(IntoElement)]
pub struct TypingDots { .. }
impl TypingDots {
    pub fn new(id: impl Into<ElementId>, phrase: impl Into<SharedString>, colors: [Color; DOTS]) -> Self;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewMode {
    #[default]
    Mosaic,
    Grid,
    List,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ViewerEvent {
    Clicked(ImagePoint),
    FailedToOpen,
}

#[derive(IntoElement)]
pub struct Weave { .. }
impl Weave {
    pub fn new(id: impl Into<ElementId>, content: impl IntoElement) -> Self;
    pub fn radius(mut self, radius: f32) -> Self;
    pub fn background(mut self, background: Color) -> Self;
}

#[derive(IntoElement)]
pub struct WindowFrame { .. }
impl WindowFrame {
    pub fn new(plate: Plate, panel: impl IntoElement) -> Self;
    pub fn in_sidebar(mut self, item: impl IntoElement) -> Self;
    pub fn tool(mut self, tool: impl IntoElement) -> Self;
    pub fn inspector(mut self, inspector: impl IntoElement) -> Self;
    pub fn overlay(mut self, overlay: Overlay) -> Self;
    pub fn sidebar_column(mut self, column: ColumnState) -> Self;
    pub fn inspector_column(mut self, column: ColumnState) -> Self;
    pub fn on_collapse(mut self, action: impl Fn(&mut Window, &mut App) + 'static) -> Self;
}

pub mod actions {
    pub struct CopyText;
    pub struct CutText;
    pub struct PasteText;
    pub struct Redo;
    pub struct SelectAll;
    pub struct Undo;
    pub struct Close;
    pub struct Confirm;
    pub struct FocusNext;
    pub struct FocusPrevious;
    pub struct OpenItemMenu;
    pub struct Find;
    pub struct LargerText;
    pub struct SmallerText;
    pub struct StandardText;
}

pub fn fly_to(departure: Bounds<Pixels>, folder: impl Into<ElementId>, colors: [Color; 3], window: &mut Window, cx: &mut App);

pub fn follow_system(window: &Window, cx: &mut App);

pub fn init(cx: &mut App, brand: Brand, mode: ColorMode) -> Result<()>;

pub fn on_text_size(cx: &mut App, action: impl Fn(TextSize, &mut App) + 'static) -> Subscription;

pub fn read_clipboard(cx: &App) -> Task<Option<ClipboardItem>>;

pub fn scaled(points: f32) -> Rems;

pub fn set_appearance(cx: &mut App, appearance: Appearance);

pub fn set_brand(cx: &mut App, brand: Brand, glyph: Glyph);

pub fn set_color_mode(cx: &mut App, mode: ColorMode);

pub fn set_contrast(cx: &mut App, contrast: Contrast);

pub fn set_glyph(cx: &mut App, glyph: Glyph);

pub fn set_motion(cx: &mut App, motion: Motion);

pub fn set_text_size(cx: &mut App, size: TextSize);

pub fn text_size(cx: &App) -> TextSize;

pub fn to_hsla(color: Color) -> Hsla;
```
