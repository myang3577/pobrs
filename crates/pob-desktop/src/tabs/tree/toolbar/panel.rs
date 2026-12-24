//! The toolbar and the panel at the right of a passive tree or an atlas tree, and the search of
//! both trees.

use gpui::{
    App, ClickEvent, Context, Div, Entity, Hsla, IntoElement, Pixels, SharedString, Stateful,
    Window, div, prelude::*, px,
};
use pob_tree_model::search::MatchStep;
use rubigo::{Button, Icon, IconName, TextInput, Theme};

use crate::tabs::tree::interaction::keys::{SEARCH_CONTEXT, SearchPrev};

/// The width of the panel.
const PANEL_WIDTH: Pixels = px(300.);
/// The padding of the panel.
pub(crate) const PANEL_PADDING: Pixels = px(14.);
/// The least and the greatest width of the search field in a tree toolbar.
const SEARCH_WIDTH: (f32, f32) = (110., 230.);

/// The bar at the top of a passive tree or an atlas tree.
pub(crate) fn toolbar_bar(id: &'static str, cx: &App) -> Div {
    let theme = Theme::get(cx);
    div()
        .debug_selector(move || id.to_owned())
        .flex()
        .flex_none()
        .flex_wrap()
        .items_center()
        .gap(px(8.))
        .px(px(12.))
        .py(px(8.))
        .bg(theme.colors.surface)
        .border_b_1()
        .border_color(theme.colors.hairline)
        .text_size(theme.text.compact)
        .text_color(theme.colors.text)
}

/// The search, the panel button, and the menu at the right of a tree toolbar, kept on one line.
pub(crate) fn toolbar_end<V: 'static>(
    input: &Entity<TextInput>,
    matches: &Matches<'_>,
    on_step: fn(&mut V, MatchStep, &mut Context<V>),
    panel_button: impl IntoElement,
    more_id: &'static str,
    more_menu: impl IntoElement,
    cx: &Context<V>,
) -> Div {
    let (least, greatest) = SEARCH_WIDTH;
    let search = div()
        .flex()
        .flex_1()
        .items_center()
        .justify_end()
        .gap(px(8.))
        .children(search_steps(input, matches, on_step, cx))
        .child(
            search_field(input, on_step, cx)
                .flex_1()
                .min_w(px(least))
                .max_w(px(greatest)),
        );
    div()
        .flex()
        .flex_1()
        .items_center()
        .gap(px(8.))
        .child(search)
        .child(panel_button)
        .child(
            div()
                .debug_selector(move || more_id.to_owned())
                .flex_none()
                .child(more_menu),
        )
}

/// The heading of the panel at the right of a tree: an icon, a title, and a close button.
pub(crate) fn panel_heading(
    icon: IconName,
    icon_color: Hsla,
    title: &'static str,
    close_id: &'static str,
    close_label: &'static str,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(Icon::new(icon).size(theme.text.title).color(icon_color))
        .child(
            div()
                .flex_1()
                .font_weight(theme.text.section_weight)
                .text_size(theme.text.size)
                .child(title),
        )
        .child(
            Button::new(close_id, close_label)
                .icon_only(IconName::X)
                .compact()
                .on_click(on_close),
        )
}

/// The frame of the panel, a column at the full height of the page.
pub(crate) fn panel_frame(id: &'static str, cx: &App) -> Stateful<Div> {
    let theme = Theme::get(cx);
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .flex()
        .flex_col()
        .flex_none()
        .w(PANEL_WIDTH)
        .h_full()
        .min_h_0()
        .gap(px(12.))
        .bg(theme.colors.surface)
        .border_l_1()
        .border_color(theme.colors.hairline)
        .text_size(theme.text.compact)
        .text_color(theme.colors.text)
}

/// The passives that a search found.
pub(crate) struct Matches<'a> {
    pub(crate) ids: &'a [u32],
    /// The match that the last step centered.
    pub(crate) current: Option<u32>,
}

impl Matches<'_> {
    /// The number of matches, with the position of the current one.
    fn text(&self) -> SharedString {
        let position = self
            .current
            .and_then(|current| self.ids.iter().position(|&id| id == current));
        match (self.ids.len(), position) {
            (0, _) => "No matches".into(),
            (1, _) => "1 match".into(),
            (count, None) => format!("{count} matches").into(),
            (count, Some(index)) => format!("{} of {count} matches", index + 1).into(),
        }
    }
}

/// The number of matches of the query of `input` and the buttons that step through them. Shows
/// nothing without a query.
pub(crate) fn search_steps<V: 'static>(
    input: &Entity<TextInput>,
    matches: &Matches<'_>,
    on_step: fn(&mut V, MatchStep, &mut Context<V>),
    cx: &Context<V>,
) -> Option<Div> {
    if input.read(cx).text().is_empty() {
        return None;
    }
    let step_button = |id: &'static str, label: &'static str, icon, step: MatchStep| {
        Button::new(id, label)
            .icon_only(icon)
            .compact()
            .disabled(matches.ids.is_empty())
            .on_click(cx.listener(move |view, _, _, cx| on_step(view, step, cx)))
    };
    Some(
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .debug_selector(|| "tree-search-count".to_owned())
                    .flex_1()
                    .text_color(Theme::get(cx).colors.text_muted)
                    .child(matches.text()),
            )
            .child(step_button(
                "tree-search-previous",
                "Previous match (Shift+Enter)",
                IconName::ChevronLeft,
                MatchStep::Previous,
            ))
            .child(step_button(
                "tree-search-next",
                "Next match (Enter)",
                IconName::ChevronRight,
                MatchStep::Next,
            )),
    )
}

/// The search field `input`, with `Shift+Enter` for the previous match.
pub(crate) fn search_field<V: 'static>(
    input: &Entity<TextInput>,
    on_step: fn(&mut V, MatchStep, &mut Context<V>),
    cx: &Context<V>,
) -> Stateful<Div> {
    div()
        .id("tree-search-wrap")
        .debug_selector(|| "tree-search".to_owned())
        .key_context(SEARCH_CONTEXT)
        .on_action(cx.listener(move |view, _: &SearchPrev, _, cx| {
            on_step(view, MatchStep::Previous, cx);
        }))
        .child(input.clone())
}

/// A muted line of help.
pub(crate) fn hint(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    div()
        .text_color(Theme::get(cx).colors.text_muted)
        .child(text.into())
}

#[cfg(test)]
mod tests {
    use super::Matches;

    #[test]
    fn the_match_text_shows_the_position_of_the_current_match() {
        let text = |ids: &[u32], current| Matches { ids, current }.text().to_string();
        assert_eq!(text(&[], None), "No matches");
        assert_eq!(text(&[7], Some(7)), "1 match");
        assert_eq!(text(&[7, 8, 9], None), "3 matches");
        assert_eq!(text(&[7, 8, 9], Some(8)), "2 of 3 matches");
    }
}
