//! The notable lists of the Anoint Item dialog: the notables that match the search, or the
//! ranked notables with their stat changes. Each one is a button that chooses it, and pointing
//! at one shows the item with that anoint.

use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};
use pob_session::views::DeltaDirection;
use pob_session::views::items::crafting::anoint::{
    MAX_ANOINT_RESULTS, delta_badge, filter_notables,
};
use rubigo::Theme;

use super::AnointDialog;
use crate::widgets::colors;
use crate::widgets::form::toggle_button::ToggleButton;
use crate::widgets::keywords::KeywordText;
use crate::widgets::passive_tooltip::recipe_line;

/// The most height of a list before it scrolls.
const LIST_MAX_HEIGHT: f32 = 180.;

/// A list of options.
fn picker_list(id: &'static str, rows: Vec<AnyElement>) -> Div {
    div().child(
        div()
            .id(id)
            .debug_selector(move || id.to_owned())
            .flex()
            .flex_col()
            .gap(px(3.))
            .max_h(px(LIST_MAX_HEIGHT))
            .overflow_y_scroll()
            .children(rows),
    )
}

impl AnointDialog {
    /// A button of the list that chooses notable `name`.
    fn option(&self, name: &str, content: Div, cx: &mut Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        let selected = self.selected.as_deref() == Some(name);
        let chosen = name.to_owned();
        let selector = format!("anoint-option-{name}");
        let mut row = div()
            .id(SharedString::from(selector.clone()))
            .toggle_button(selected)
            .aria_label(name.to_owned())
            .debug_selector(move || selector.clone())
            .w_full()
            .px(px(8.))
            .py(px(5.))
            .border_l_2()
            .border_color(gpui::transparent_black())
            .text_color(theme.controls.button.text.normal)
            .child(content);
        if selected {
            row = row
                .bg(theme.colors.selection_fill)
                .border_color(theme.colors.accent_line)
                .text_color(gpui::white());
        }
        if self.saving {
            row = row.opacity(theme.controls.disabled_opacity);
        } else {
            let hover = theme.controls.button.bg.hover;
            let focus = theme.colors.accent;
            row = row
                .tab_index(0)
                .cursor_pointer()
                .focus_visible(move |style| style.border_color(focus))
                .hover(move |style| style.bg(hover).text_color(gpui::white()))
                .on_click(cx.listener(move |d, _, _, cx| d.select(chosen.clone(), cx)));
        }
        let pointed = name.to_owned();
        row = row.on_hover(cx.listener(move |d, hovered: &bool, _, cx| {
            d.hover(&pointed, *hovered, cx);
        }));
        row.into_any_element()
    }

    /// The recipe of a notable with its icons, if it has one.
    fn recipe(&self, recipe: &[String], cx: &Context<Self>) -> Option<Div> {
        let ingredients = self.ingredients.get(recipe)?;
        (!ingredients.is_empty()).then(|| recipe_line(ingredients, Theme::get(cx)))
    }

    /// The notables that match `query`: the name, the recipe, and the stats.
    pub(super) fn render_manual(&self, query: &str, cx: &mut Context<Self>) -> Div {
        let muted = Theme::get(cx).colors.text_muted;
        let rows = filter_notables(&self.notables, query)
            .into_iter()
            .map(|notable| {
                let line = div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(Theme::get(cx).space.xxs)
                    .child(
                        div()
                            .flex_none()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(notable.name.clone()),
                    )
                    .children(self.recipe(&notable.recipe, cx).map(Styled::flex_none));
                let stats = format!("— {}", notable.stats.join("; "));
                let line = if notable.stats.is_empty() {
                    line
                } else {
                    line.children(stats.split_whitespace().enumerate().map(|(index, word)| {
                        div()
                            .debug_selector(|| format!("anoint-stat-{}-{index}", notable.name))
                            .flex_none()
                            .text_color(muted)
                            .child(word.to_owned())
                    }))
                };
                self.option(&notable.name, line, cx)
            })
            .collect();
        picker_list("anoint-options", rows)
    }

    /// The ranked notables: the name and its stat change, the recipe, and the stats.
    pub(super) fn render_ranked(&self, cx: &mut Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let (muted, small) = (theme.colors.text_muted, theme.text.small);
        let rows = self
            .ranking
            .entries()
            .iter()
            .take(MAX_ANOINT_RESULTS)
            .map(|entry| {
                let (direction, badge) = delta_badge(entry);
                let color = match direction {
                    DeltaDirection::Positive => colors::ok(),
                    DeltaDirection::Negative => colors::danger(),
                    DeltaDirection::Neutral => muted,
                };
                let mut content = div().flex().flex_col().gap(px(2.)).child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .font_weight(gpui::FontWeight::BOLD)
                                .child(entry.name.clone()),
                        )
                        .child(div().text_size(small).text_color(color).child(badge)),
                );
                if let Some(recipe) = self.recipe(&entry.recipe, cx) {
                    content = content.child(recipe);
                }
                if !entry.stats.is_empty() {
                    content = content.child(
                        div()
                            .text_size(small)
                            .text_color(muted)
                            .child(joined_stats(&entry.stats)),
                    );
                }
                self.option(&entry.name, content, cx)
            })
            .collect();
        picker_list("anoint-ranked-options", rows)
    }
}

/// The stat lines of a notable in one text, with `; ` between them.
fn joined_stats(stats: &[String]) -> KeywordText {
    const SEPARATOR: &str = "; ";
    let mut start = 0;
    let ranges: Vec<_> = stats
        .iter()
        .map(|stat| {
            let range = start..start + stat.len();
            start = range.end + SEPARATOR.len();
            range
        })
        .collect();
    KeywordText::new("stats", stats.join(SEPARATOR)).with_client_texts(ranges)
}
