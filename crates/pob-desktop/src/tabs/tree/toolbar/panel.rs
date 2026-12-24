//! The panel at the right of a passive tree or an atlas tree: whether it shows, its frame, and
//! its search. All trees of the app share one state, which the settings keep for the next launch.

use gpui::{
    App, Context, Div, Entity, Global, IntoElement, Pixels, SharedString, Stateful, div,
    prelude::*, px,
};
use pob_session::BuildSession;
use pob_tree_model::search::MatchStep;
use rubigo::{Button, IconName, TextInput, Theme};

use crate::tabs::tree::interaction::keys::{SEARCH_CONTEXT, SearchPrev, ToggleTreePanel};

/// The width of the panel.
const PANEL_WIDTH: Pixels = px(300.);

/// Whether the panel shows.
struct TreePanel {
    open: bool,
}

impl Global for TreePanel {}

/// Reads the state of the last launch from the settings of `session`, once per launch.
pub(crate) fn restore(session: &BuildSession, cx: &mut App) {
    if !cx.has_global::<TreePanel>() {
        set_open(session.tree_panel_open(), cx);
    }
}

/// Whether the panel shows.
pub(crate) fn is_open(cx: &App) -> bool {
    cx.try_global::<TreePanel>().is_none_or(|panel| panel.open)
}

/// Shows or hides the panel of every tree.
pub(crate) fn set_open(open: bool, cx: &mut App) {
    cx.set_global(TreePanel { open });
}

/// Calls `on_change` when the panel opens or closes.
pub(crate) fn observe<V: 'static>(
    on_change: fn(&mut V, &mut Context<V>),
    cx: &mut Context<V>,
) -> gpui::Subscription {
    cx.observe_global::<TreePanel>(on_change)
}

/// The button that closes the open panel or opens the closed one.
pub(crate) fn toggle_button(cx: &App) -> Button {
    let (label, icon) = if is_open(cx) {
        ("Hide the panel", IconName::PanelRightClose)
    } else {
        ("Show the panel", IconName::PanelRightOpen)
    };
    Button::new("tree-panel-toggle", label)
        .icon_only(icon)
        .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleTreePanel), cx))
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

/// The search of the panel, with the button that closes the panel. With a query it shows the
/// number of matches and the buttons that step through them.
pub(crate) fn search_section<V: 'static>(
    input: &Entity<TextInput>,
    matches: &Matches<'_>,
    on_step: fn(&mut V, MatchStep, &mut Context<V>),
    cx: &Context<V>,
) -> Div {
    let theme = Theme::get(cx);
    let has_query = !input.read(cx).text().is_empty();
    let step_button = |id: &'static str, label: &'static str, icon, step: MatchStep| {
        Button::new(id, label)
            .icon_only(icon)
            .compact()
            .disabled(matches.ids.is_empty())
            .on_click(cx.listener(move |view, _, _, cx| on_step(view, step, cx)))
    };
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(search_field(input, on_step, cx).flex_1().min_w_0())
                .child(toggle_button(cx)),
        )
        .when(has_query, |section| {
            section.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .debug_selector(|| "tree-search-count".to_owned())
                            .flex_1()
                            .text_color(theme.colors.text_muted)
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
        })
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
