//! The Implicits (`PoE` 1) or Enchants (`PoE` 2) panel and the Roll Ranges panel of the Corrupt
//! Item dialog.

use std::sync::Arc;

use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};
use pob_build::CorruptModOption;
use pob_session::views::items::mod_dialogs::corrupt::{
    active_source, roll_label, roll_value, slot_label, slot_options, takes_downside,
};
use pob_session::views::items::mod_dialogs::sort_by_score;
use rubigo::Theme;

use super::super::{control_group, control_row, muted, sort_options, tooltip_select};
use super::CorruptDialog;
use crate::tabs::items::select::choice::Choice;
use crate::tabs::items::select::option_tooltips::{OptionTooltips, PreviewQuery};
use crate::widgets::keywords::KeywordText;

/// Width of a Roll Ranges slider.
const SLIDER_WIDTH: f32 = 130.;

impl CorruptDialog {
    /// Adds the drop-downs of the slots up to `count`.
    fn ensure_slots(&mut self, count: usize, cx: &mut Context<Self>) {
        while self.slots.len() < count {
            let index = self.slots.len();
            let tooltips = OptionTooltips::default();
            let id = format!("corrupt-slot-{index}");
            let label = slot_label(self.game, index, count);
            let (choice, subscription) = Choice::new(
                tooltip_select((&id, &label), &tooltips, &self.session, cx),
                move |d: &Self| d.slots.get(index).map(|(choice, ..)| choice),
                move |d: &mut Self, value, cx| d.set_slot(index, value, cx),
                cx,
            );
            self.slots.push((choice, subscription, tooltips));
        }
    }

    /// The modifiers and the downside modifiers of the active source, sorted by the stat.
    fn sorted_pools(&self) -> (Vec<CorruptModOption>, Vec<CorruptModOption>) {
        let Some(source) = self
            .options
            .as_ref()
            .and_then(|options| active_source(options, &self.chosen_source))
        else {
            return (Vec::new(), Vec::new());
        };
        let (mut mods, mut downside) = (source.mods.clone(), source.downside_mods.clone());
        if self.ranking.sorting() {
            sort_by_score(&mut mods, |entry| self.ranking.score(&entry.id));
            sort_by_score(&mut downside, |entry| self.ranking.score(&entry.id));
        }
        (mods, downside)
    }

    /// Shows the sources, the sort, and the modifiers of each slot.
    pub(super) fn sync_controls(&mut self, cx: &mut Context<Self>) {
        let Some(options) = self.options.as_ref() else {
            return;
        };
        let sources: Vec<(String, String)> = options
            .sources
            .iter()
            .map(|entry| (entry.source.clone(), entry.source.clone()))
            .collect();
        let single = sources.len() <= 1;
        let Some(source) = active_source(options, &self.chosen_source).cloned() else {
            return;
        };
        self.source.set(sources, Some(&source.source), single, cx);
        let stat = self.ranking.stat().to_owned();
        self.sort
            .set(sort_options(self.game), Some(&stat), false, cx);
        if source.implicits_locked {
            return;
        }
        self.ensure_slots(source.slot_count, cx);
        let (mods, downside) = self.sorted_pools();
        let revision = self.session.read(cx).build_revision();
        let (item_id, name) = (self.item_id, source.source.clone());
        let query: PreviewQuery =
            Arc::new(move |session, ids| session.corrupt_mod_previews(item_id, &name, ids));
        for index in 0..source.slot_count {
            let pool = if takes_downside(&source, index) {
                &downside
            } else {
                &mods
            };
            let shown = slot_options(&source, index, pool, &self.selections);
            let entries = std::iter::once(("None".to_owned(), String::new()))
                .chain(
                    shown
                        .iter()
                        .map(|entry| (entry.label.clone(), entry.id.clone())),
                )
                .collect();
            let tooltips = shown
                .iter()
                .map(|entry| Some((entry.id.clone(), entry.lines.clone())));
            let current = self.selections.get(index).cloned().unwrap_or_default();
            let (choice, _, slot_tooltips) = &mut self.slots[index];
            slot_tooltips.set_modifiers(
                std::iter::once(None).chain(tooltips),
                Arc::clone(&query),
                revision,
            );
            choice.set(entries, Some(&current), false, cx);
        }
    }

    /// Asks for the item text after each modifier of the active source, to sort them.
    pub(super) fn request_previews(&mut self, cx: &mut Context<Self>) {
        let source = self
            .options
            .as_ref()
            .and_then(|options| active_source(options, &self.chosen_source));
        let name = source.map_or_default(|entry| entry.source.clone());
        let keys = match source {
            Some(source) if self.ranking.sorting() => source
                .mods
                .iter()
                .chain(&source.downside_mods)
                .map(|entry| entry.id.clone())
                .collect(),
            _ => Vec::new(),
        };
        let item_id = self.item_id;
        self.ranking.request(
            keys,
            move |session, ids| session.corrupt_mod_previews(item_id, &name, ids),
            cx,
        );
    }

    /// The source, the sort, and the slot drop-downs.
    pub(super) fn render_implicits(&self, cx: &Context<Self>) -> AnyElement {
        let header = control_group()
            .child(control_row("Source:", self.source.tagged(cx), cx))
            .child(control_row("Sort by:", self.sort.tagged(cx), cx));
        let source = self
            .options
            .as_ref()
            .and_then(|options| active_source(options, &self.chosen_source));
        let mut panel = div().flex().flex_col().gap(px(10.)).child(header);
        match source {
            Some(source) if source.implicits_locked => {
                panel = panel.child(muted("This item's implicits cannot be changed.", cx));
            }
            Some(source) => {
                panel = panel.children(self.slots.iter().take(source.slot_count).enumerate().map(
                    |(index, (choice, ..))| {
                        control_row(
                            slot_label(self.game, index, source.slot_count),
                            choice.tagged(cx),
                            cx,
                        )
                    },
                ));
            }
            None => {}
        }
        panel.into_any_element()
    }

    /// One multiplier slider per scalable explicit modifier.
    pub(super) fn render_rolls(&self, cx: &Context<Self>) -> AnyElement {
        let lines = self
            .options
            .as_ref()
            .map_or(&[][..], |options| options.roll_ranges.as_slice());
        if lines.is_empty() {
            return muted("No scalable explicit modifiers.", cx).into_any_element();
        }
        let theme = Theme::get(cx);
        let rows = lines
            .iter()
            .zip(&self.rolls)
            .enumerate()
            .map(|(index, (line, roll))| {
                let value = roll_value(line, &self.roll_values);
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(7.))
                    .child(
                        div()
                            .text_size(theme.text.compact)
                            .text_color(theme.colors.text_muted)
                            .child(pob_format::localize_number(&format!("{value:.2}"))),
                    )
                    .child(div().w(px(SLIDER_WIDTH)).child(roll.slider.clone()))
                    .child(div().flex_1().child(KeywordText::new(
                        ("corrupt-roll-label", index),
                        roll_label(line, value).to_owned(),
                    )))
            });
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .pt(px(6.))
            .border_t_1()
            .border_color(theme.colors.hairline)
            .children(rows)
            .into_any_element()
    }
}
