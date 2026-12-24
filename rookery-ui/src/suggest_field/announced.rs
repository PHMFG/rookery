use gpui::accesskit::Live;
use gpui::prelude::FluentBuilder;
use gpui::{
    AccessibleAction, Context, Div, InteractiveElement, IntoElement, ParentElement, Pixels, Role,
    Stateful, StatefulInteractiveElement, Styled, div, px,
};
use rookery_tokens::height;

use super::{List, MARGIN, SuggestField, count_label, top_of};
use crate::layer::{Placement, land};

impl<C: Clone + PartialEq + 'static> SuggestField<C> {
    pub(super) fn announced(
        &self,
        list: &List<C>,
        visible: Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<C> {
        let in_view = list.in_view(visible);
        let highlighted = self.highlighted();
        let far = highlighted.filter(|index| !in_view.contains(index));
        let options: Vec<_> = in_view
            .chain(far)
            .map(|index| announced_option(list, index, highlighted == Some(index), cx))
            .collect();
        let frame = div()
            .id("lista")
            .role(Role::ListBox)
            .aria_label(self.name.clone())
            .relative()
            .w_full()
            .h(visible + px(2.0 * MARGIN))
            .children(options);
        let count = div()
            .id("quantas")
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
    cx: &mut Context<SuggestField<C>>,
) -> Stateful<Div> {
    let option = &list.options[index];
    let place = format!("{} de {}", index + 1, list.options.len());
    let description = match option.number {
        Some(number) => format!("{number}, opção {place}"),
        None => format!("opção {place}"),
    };
    let key = option.key.clone();
    let element = cx.weak_entity();
    div()
        .id(("opcao", index))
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
        .top(px(MARGIN) + top_of(index) + list.handle.offset().y)
        .left(px(MARGIN))
        .right(px(MARGIN))
        .h(px(height::CONTROL))
}
