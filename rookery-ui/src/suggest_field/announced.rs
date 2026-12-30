use gpui::accesskit::Live;
use gpui::prelude::FluentBuilder;
use gpui::{
    AccessibleAction, Context, Div, InteractiveElement, IntoElement, ParentElement, Pixels, Role,
    Stateful, StatefulInteractiveElement, Styled, div,
};
use rookery_tokens::height;

use super::{List, MARGIN, SuggestField, count_label, top_of};
use crate::layer::{Placement, land};
use crate::scale::{UiScale, scaled};

impl<C: Clone + PartialEq + 'static> SuggestField<C> {
    pub(super) fn announced(
        &self,
        list: &List<C>,
        visible: Pixels,
        scale: UiScale,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<C> {
        let in_view = list.in_view(visible, scale);
        let highlighted = self.highlighted();
        let far = highlighted.filter(|index| !in_view.contains(index));
        let options: Vec<_> = in_view
            .chain(far)
            .map(|index| announced_option(list, index, highlighted == Some(index), scale, cx))
            .collect();
        let frame = div()
            .id("list")
            .role(Role::ListBox)
            .aria_label(self.name.clone())
            .relative()
            .w_full()
            .h(visible + scale.draw(2.0 * MARGIN))
            .children(options);
        let count = div()
            .id("count")
            .role(Role::Status)
            .aria_value(count_label(list.options.len()))
            .a11y_synthetic_children(|tree| tree.parent_node().set_live(Live::Polite));
        land(div().child(frame).child(count), Placement::BelowSameWidth)
    }
}

fn announced_option<C: Clone + PartialEq + 'static>(
    list: &List<C>,
    index: usize,
    highlighted: bool,
    scale: UiScale,
    cx: &mut Context<SuggestField<C>>,
) -> Stateful<Div> {
    let option = &list.options[index];
    let place = format!("{} of {}", index + 1, list.options.len());
    let description = match option.number {
        Some(number) => format!("{number}, option {place}"),
        None => format!("option {place}"),
    };
    let key = option.key.clone();
    let element = cx.weak_entity();
    div()
        .id(("option", index))
        .role(Role::ListBoxOption)
        .aria_label(option.name.clone())
        .aria_description(description)
        .aria_position_in_set(index + 1)
        .aria_size_of_set(list.options.len())
        .aria_selected(highlighted)
        .when(highlighted, |option| option.aria_active_descendant())
        .on_a11y_action(AccessibleAction::Click, move |_, _, cx| {
            let _control_gone = element.update(cx, |element, cx| element.select(&key, cx));
        })
        .absolute()
        .top(scale.draw(MARGIN) + top_of(index, scale) + list.handle.offset().y)
        .left(scaled(MARGIN))
        .right(scaled(MARGIN))
        .h(scaled(height::CONTROL))
}
