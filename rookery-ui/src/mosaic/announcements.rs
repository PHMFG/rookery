use std::cell::RefCell;
use std::rc::Rc;

use gpui::accesskit::{self, NodeId};
use gpui::prelude::FluentBuilder;
use gpui::{
    AccessibleAction, AnyElement, App, Context, Div, Entity, InteractiveElement, IntoElement,
    Pixels, Role, Stateful, StatefulInteractiveElement, Styled, Window, div,
};

use super::Mosaic;
use super::arrangement::ViewMode;
use super::painting::{ItemPainting, SelectionMark};

pub(super) struct Announced {
    pub index: usize,
    pub node: accesskit::Node,
    pub key: Option<NodeId>,
}

struct Spoken {
    name: String,
    detail: Option<String>,
}

pub(super) type AnnouncedList = Rc<RefCell<Vec<Announced>>>;

impl Mosaic {
    fn announce(
        &self,
        paintings: &[ItemPainting],
        window: &Window,
    ) -> (Vec<Announced>, Option<Stateful<Div>>) {
        let focused = self.focused().filter(|_| self.focus.is_focused(window));
        let total = self.source.total();
        let announced = paintings
            .iter()
            .filter(|painting| focused != Some(painting.index))
            .map(|painting| Announced {
                index: painting.index,
                node: item_node(painting, self.spoken(painting), total, window),
                key: None,
            })
            .collect();
        let current = paintings
            .iter()
            .find(|painting| focused == Some(painting.index))
            .map(|painting| focused_item(painting, self.spoken(painting), total));
        (announced, current)
    }

    fn spoken(&self, painting: &ItemPainting) -> Spoken {
        Spoken {
            name: self.source.name(painting.index),
            detail: match self.view {
                ViewMode::Mosaic | ViewMode::Grid => self.source.badge(painting.index),
                ViewMode::List => self.spoken_data(&painting.data),
            },
        }
    }

    fn select_from_reader(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        if self.has_drawn_this_source() {
            self.land_on(index, cx, |choice| choice.only(index));
        }
    }

    pub(super) fn has_drawn_this_source(&self) -> bool {
        self.first_visible.is_some()
    }
}

fn item_node(
    painting: &ItemPainting,
    spoken: Spoken,
    total: usize,
    window: &Window,
) -> accesskit::Node {
    let scale = window.scale_factor();
    let to_pixels = |point: Pixels| f64::from(f32::from(point) * scale);
    let mut node = accesskit::Node::new(Role::ListBoxOption);
    node.set_label(spoken.name);
    if let Some(detail) = spoken.detail {
        node.set_description(detail);
    }
    node.set_selected(painting.mark == SelectionMark::Selected);
    node.set_position_in_set(painting.index + 1);
    node.set_size_of_set(total);
    node.set_bounds(accesskit::Rect {
        x0: to_pixels(painting.slot.item.left()),
        y0: to_pixels(painting.slot.item.top()),
        x1: to_pixels(painting.slot.item.right()),
        y1: to_pixels(painting.slot.item.bottom()),
    });
    node.add_action(accesskit::Action::Click);
    node.add_action(accesskit::Action::ShowContextMenu);
    node
}

fn focused_item(painting: &ItemPainting, spoken: Spoken, total: usize) -> Stateful<Div> {
    div()
        .id(("item", painting.index))
        .role(Role::ListBoxOption)
        .aria_label(spoken.name)
        .when_some(spoken.detail, |item, detail| item.aria_description(detail))
        .aria_selected(painting.mark == SelectionMark::Selected)
        .aria_position_in_set(painting.index + 1)
        .aria_size_of_set(total)
        .aria_active_descendant()
        .w(painting.slot.item.size.width)
        .h(painting.slot.item.size.height)
}

pub(super) fn announce(
    mosaic: &Entity<Mosaic>,
    paintings: &[ItemPainting],
    announced: &AnnouncedList,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    if !window.is_a11y_active() {
        return None;
    }
    let (items, current) = mosaic.read(cx).announce(paintings, window);
    *announced.borrow_mut() = items;
    let index = mosaic.read(cx).focused()?;
    let place = paintings
        .iter()
        .find(|painting| painting.index == index)?
        .slot
        .item;
    let to_open = mosaic.clone();
    let mut current = current?
        .on_a11y_action(AccessibleAction::ShowContextMenu, move |_, window, cx| {
            to_open.update(cx, |mosaic, cx| {
                mosaic.request_menu_from_reader(index, window, cx);
            });
        })
        .into_any_element();
    current.prepaint_as_root(place.origin, place.size.map(Into::into), window, cx);
    Some(current)
}

pub(super) fn listen_for_clicks(
    mosaic: &Entity<Mosaic>,
    announced: &[Announced],
    window: &mut Window,
) {
    for announced_item in announced {
        let Some(key) = announced_item.key else {
            continue;
        };
        let index = announced_item.index;
        let (to_select, to_open) = (mosaic.clone(), mosaic.clone());
        window.on_a11y_action(key, accesskit::Action::Click, move |_, window, cx| {
            to_select.update(cx, |mosaic, cx| {
                mosaic.select_from_reader(index, window, cx);
            });
        });
        window.on_a11y_action(
            key,
            accesskit::Action::ShowContextMenu,
            move |_, window, cx| {
                to_open.update(cx, |mosaic, cx| {
                    mosaic.request_menu_from_reader(index, window, cx);
                });
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui::{KeyDownEvent, Keystroke, TestAppContext};
    use rookery_tokens::{Brand, ColorMode, neutral};

    use super::*;
    use crate::mosaic::{MosaicEvent, Tile, TileSource};
    use crate::selection::Selection;

    struct Squares(usize);

    impl TileSource for Squares {
        fn total(&self) -> usize {
            self.0
        }

        fn tile(&self, _index: usize) -> Tile {
            Tile {
                width: 1.0,
                height: 1.0,
                color: neutral::N300,
            }
        }

        fn thumbnail(&self, _index: usize) -> Option<Vec<u8>> {
            None
        }
    }

    #[gpui::test]
    fn the_area_shows_the_focus_only_while_no_item_has_it(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx, Brand::NEUTRAL, ColorMode::Light))
            .expect("the fonts come with the package");
        let (mosaic, cx) = cx.add_window_view(|_, cx| Mosaic::new(Arc::new(Squares(5)), cx));
        cx.update(|window, _| window.activate_window());
        for (keys, area, item) in [
            ("a", false, None),
            ("tab", true, None),
            ("right", false, Some(0)),
            ("escape", true, None),
        ] {
            cx.simulate_event(KeyDownEvent {
                keystroke: Keystroke::parse(keys).expect("a known key"),
                is_held: false,
                prefer_character_input: false,
            });
            cx.update(|window, cx| {
                let mosaic = mosaic.read(cx);
                assert_eq!(mosaic.area_has_the_focus(window), area, "{keys}");
                assert_eq!(mosaic.focused(), item, "{keys}");
            });
        }
    }

    #[gpui::test]
    fn the_menu_from_the_reader_takes_the_item_or_the_whole_selection(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx, Brand::NEUTRAL, ColorMode::Light))
            .expect("the fonts come with the package");
        let (mosaic, cx) = cx.add_window_view(|_, cx| Mosaic::new(Arc::new(Squares(5)), cx));
        let requests = Rc::<RefCell<usize>>::default();
        let counted = Rc::clone(&requests);
        cx.update(|_, cx| {
            cx.subscribe(&mosaic, move |_, event, _| {
                if let MosaicEvent::MenuRequested(_) = event {
                    *counted.borrow_mut() += 1;
                }
            })
            .detach();
        });
        for (before, index, after) in [
            (Selection::none(), 3, Selection::only(3)),
            (Selection::only(3), 1, Selection::only(1)),
            (Selection::from_range(1..4), 2, Selection::from_range(1..4)),
        ] {
            cx.update(|window, cx| {
                mosaic.update(cx, |mosaic, cx| {
                    mosaic.set_selection(before, cx);
                    mosaic.request_menu_from_reader(index, window, cx);
                    assert_eq!(*mosaic.selection(), after);
                });
            });
        }
        assert_eq!(*requests.borrow(), 3);
    }

    #[gpui::test]
    fn a_reader_click_before_the_frame_does_not_select_another_item(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx, Brand::NEUTRAL, ColorMode::Light))
            .expect("the fonts come with the package");
        let (mosaic, cx) = cx.add_window_view(|_, cx| Mosaic::new(Arc::new(Squares(5)), cx));
        cx.update(|window, cx| {
            mosaic.update(cx, |mosaic, cx| {
                mosaic.select_from_reader(4, window, cx);
                assert_eq!(*mosaic.selection(), Selection::only(4));
                mosaic.remove(&Selection::only(0), Arc::new(Squares(4)), cx);
                mosaic.select_from_reader(4, window, cx);
                assert!(
                    mosaic.selection().is_empty(),
                    "the new list only goes up to 3"
                );
            });
        });
        cx.update(|window, cx| {
            mosaic.update(cx, |mosaic, cx| {
                mosaic.select_from_reader(3, window, cx);
                assert_eq!(*mosaic.selection(), Selection::only(3));
            });
        });
    }
}
