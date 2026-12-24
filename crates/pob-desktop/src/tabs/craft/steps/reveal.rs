//! The choice of a reveal: one card for each modifier that the player can take.

use gpui::{Context, IntoElement, ParentElement, Styled, div, prelude::*, px};
use pob_craft::pool::Slot;
use pob_session::crafting::bench::{ChoiceOption, ChoiceView, CraftingBench};
use rubigo::{Button, IconName, Panel, Theme};

use super::StepByStep;
use crate::tabs::craft::craft_hue;
use crate::tabs::craft::shared::click_area::click_area;
use crate::widgets::form::muted;

/// The least width of a card.
const CARD_WIDTH: f32 = 180.;

impl StepByStep {
    fn reveal(&self, index: usize, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            state.change(|bench| bench.reveal(index), cx);
        });
    }

    pub(super) fn render_choice(choice: &ChoiceView, cx: &Context<Self>) -> Panel {
        let cards: Vec<_> = choice
            .options
            .iter()
            .enumerate()
            .map(|(index, option)| Self::render_option(index, option, cx))
            .collect();
        let reroll = (choice.rerolls > 0).then(|| {
            Button::new(
                "craft-reroll",
                format!("Reroll options ({} left)", choice.rerolls),
            )
            .icon(IconName::RotateCcw)
            .on_click(cx.listener(|part, _, _, cx| {
                part.state.update(cx, |state, cx| {
                    state.change(CraftingBench::reroll_choice, cx);
                });
            }))
        });
        Panel::new("Choose a modifier")
            .icon(IconName::Eye, craft_hue())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(muted("The item keeps the modifier that you choose.", cx))
                    .child(div().flex().flex_wrap().gap(px(10.)).children(cards))
                    .children(reroll.map(|button| div().flex().child(button))),
            )
    }

    fn render_option(
        index: usize,
        option: &ChoiceOption,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = Theme::get(cx);
        let side = option.slot.map(|slot| match slot {
            Slot::Prefix => "Prefix",
            Slot::Suffix => "Suffix",
        });
        let title = [side, Some(option.name.as_str())];
        let title: Vec<&str> = title
            .into_iter()
            .flatten()
            .filter(|text| !text.is_empty())
            .collect();
        let label = option.lines.join(", ");
        click_area(
            ("craft-reveal", index),
            label,
            theme.controls.button.bg.hover,
            cx,
        )
        .flex_1()
        .min_w(px(CARD_WIDTH))
        .flex()
        .flex_col()
        .gap(px(6.))
        .p(px(12.))
        .bg(theme.colors.raised)
        .on_click(cx.listener(move |part, _, _, cx| part.reveal(index, cx)))
        .child(muted(title.join(" · "), cx).text_size(theme.text.small))
        .children(option.lines.iter().cloned())
    }
}
