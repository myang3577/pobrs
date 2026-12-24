//! The buffs, curses, and debuffs that apply in the calculation mode, each with its breakdown.

use gpui::{AnyElement, Context, Div, SharedString, div, prelude::*, px};
use pob_format::search::SearchQuery;
use pob_session::views::calcs_tab::{
    CalcSubject, EFFECT_ROWS, MINION_PREFIX, label_matches_search,
};
use rubigo::Theme;

use super::CalcsTab;
use super::card::{CARD_PADDING, card_frame};
use super::cells::{active_outline, breakdown_button, search_match_color};
use super::inspection::Inspected;

/// A list of effects of the shown actor.
pub(super) struct EffectLine {
    label: &'static str,
    /// Output with the names, which is unique in the list.
    output: &'static str,
    text: String,
    /// Id of the breakdown, if the list has one.
    cell: Option<String>,
}

impl EffectLine {
    /// Whether `search` shows the list. It finds the names of the effects too.
    pub(super) fn matches(&self, search: &SearchQuery) -> bool {
        [self.label, &self.text, CalcSubject::Effects.label()]
            .iter()
            .any(|text| label_matches_search(text, search))
    }
}

impl CalcsTab {
    /// The lists of effects that the calculation mode includes. None before the first calculation.
    pub(super) fn effect_lines(&self, inspected: &Inspected<'_>) -> Vec<EffectLine> {
        let Some(strings) = inspected.strings else {
            return Vec::new();
        };
        let prefix = if self.options.show_minion && inspected.has_minion {
            MINION_PREFIX
        } else {
            ""
        };
        EFFECT_ROWS
            .iter()
            .filter(|row| row.modes.contains(&self.options.mode))
            .map(|row| {
                let text = strings.get(&format!("{prefix}{}", row.output)).cloned();
                let text = text.unwrap_or_default();
                let cell = row.breakdown.filter(|_| !text.is_empty());
                EffectLine {
                    label: row.label,
                    output: row.output,
                    cell: cell.map(|breakdown| format!("{prefix}{breakdown}")),
                    text,
                }
            })
            .collect()
    }

    pub(super) fn render_effects(
        &self,
        effects: &[EffectLine],
        search: &SearchQuery,
        cx: &Context<Self>,
    ) -> Div {
        let theme = Theme::get(cx);
        let shown = effects
            .iter()
            .filter(|effect| search.is_empty() || effect.matches(search));
        card_frame(theme)
            .px(px(CARD_PADDING))
            .py(px(4.))
            .children(shown.enumerate().map(|(index, effect)| {
                self.render_effect(effect, search, cx)
                    .when(index > 0, |line| {
                        line.border_t_1().border_color(theme.colors.hairline)
                    })
            }))
    }

    fn render_effect(&self, effect: &EffectLine, search: &SearchQuery, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let label_color = if label_matches_search(effect.label, search) {
            search_match_color()
        } else {
            theme.colors.text_muted
        };
        let text = if effect.text.is_empty() {
            "None"
        } else {
            &effect.text
        };
        let content = div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .py(px(8.))
            .child(
                div()
                    .text_size(theme.text.small)
                    .text_color(label_color)
                    .child(effect.label),
            )
            .child(text.to_owned());
        let value: AnyElement = match &effect.cell {
            Some(cell) => breakdown_button(
                SharedString::from(format!("calcs-effect-{}", effect.output)),
                cell,
                content,
                effect.text.clone(),
                &self.focus,
                cx,
                |tab| &mut tab.focus,
            ),
            None => content.into_any_element(),
        };
        let active = effect.cell.as_deref();
        let active = active.is_some_and(|cell| self.focus.is_active(cell));
        div()
            .relative()
            .child(value)
            .children(active_outline(active))
    }
}
