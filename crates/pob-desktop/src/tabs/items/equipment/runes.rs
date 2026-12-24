//! The rune drop-downs of a `PoE` 2 character.

use std::collections::BTreeMap;

use gpui::{App, Context, IntoElement, ParentElement, Styled, Subscription, div, px};
use pob_session::BuildView;
use pob_session::views::items::slots::rune_slot_label;
use rubigo::{OptionIcon, SelectEntry, SelectOption, Theme};

use super::super::ItemsTab;
use super::super::select::choice::{self, Choice};
use crate::assets::item_art::{base_art_path, item_art_cache, item_art_manifest};

/// Width of the name of a rune slot.
const LABEL_WIDTH: f32 = 106.;

/// The rune drop-down of one rune slot of the character.
struct RuneControl {
    choice: Choice<Option<String>>,
    _subscription: Subscription,
}

/// The rune drop-downs, by rune slot in the order of the build.
#[derive(Default)]
pub(super) struct RuneControls {
    order: Vec<String>,
    controls: BTreeMap<String, RuneControl>,
}

impl RuneControls {
    /// A row for each rune slot, or `None` without rune slots.
    pub(super) fn render(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let muted = Theme::get(cx).colors.text_muted;
        let rows: Vec<_> = self
            .order
            .iter()
            .filter_map(|slot| {
                let control = self.controls.get(slot)?;
                Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .w(px(LABEL_WIDTH))
                                .flex_none()
                                .text_color(muted)
                                .child(rune_slot_label(slot).to_owned()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(control.choice.select().clone()),
                        ),
                )
            })
            .collect();
        (!rows.is_empty()).then(|| div().flex().flex_col().gap(px(5.)).children(rows))
    }
}

impl ItemsTab {
    fn rune_control(&mut self, slot: &str, cx: &mut Context<Self>) -> &mut RuneControl {
        if !self.equipment.runes.controls.contains_key(slot) {
            let key = slot.to_owned();
            let edit_slot = slot.to_owned();
            let art_cache = item_art_cache(cx);
            let (choice, subscription) = Choice::new(
                choice::select_with(
                    format!("rune-{slot}"),
                    rune_slot_label(slot).to_owned(),
                    |select, _| select.image_cache(art_cache),
                    cx,
                ),
                move |tab: &Self| {
                    let control = tab.equipment.runes.controls.get(&key)?;
                    Some(&control.choice)
                },
                move |tab, rune: Option<String>, cx| {
                    let slot = edit_slot.clone();
                    tab.session.update(cx, |session, cx| {
                        session.run_edit(
                            move |session| session.set_character_rune(&slot, rune.as_deref()),
                            cx,
                        );
                    });
                },
                cx,
            );
            self.equipment.runes.controls.insert(
                slot.to_owned(),
                RuneControl {
                    choice,
                    _subscription: subscription,
                },
            );
        }
        self.equipment
            .runes
            .controls
            .get_mut(slot)
            .unwrap_or_else(|| unreachable!("the rune control was inserted above"))
    }

    /// Updates the rune drop-downs for `build`.
    pub(super) fn sync_runes(&mut self, build: &BuildView, cx: &mut Context<Self>) {
        let order: Vec<String> = build
            .character_runes
            .iter()
            .map(|slot| slot.slot.clone())
            .collect();
        let runes = &mut self.equipment.runes;
        runes.controls.retain(|slot, _| order.contains(slot));
        runes.order = order;
        let manifest = (!build.character_runes.is_empty())
            .then(|| item_art_manifest(self.session.read(cx).build_session(), build.game))
            .flatten();
        let option = |label: String, base_id: Option<&str>| {
            let mut entry = SelectOption::new(label);
            entry.icon = manifest
                .as_ref()
                .zip(base_id)
                .and_then(|(manifest, base_id)| base_art_path(manifest, base_id))
                .map(OptionIcon::Asset);
            SelectEntry::Option(entry)
        };
        for slot in &build.character_runes {
            let mut options = vec![(SelectEntry::option("None"), None)];
            if let Some(rune) = &slot.rune
                && slot.options.iter().all(|option| option.name != *rune)
            {
                options.push((
                    option(
                        format!("{rune} (does not fit)"),
                        slot.rune_base_id.as_deref(),
                    ),
                    Some(rune.clone()),
                ));
            }
            options.extend(slot.options.iter().map(|rune| {
                let lines = rune.lines.join(", ");
                let label = if lines.is_empty() {
                    rune.name.clone()
                } else {
                    format!("{} — {lines}", rune.name)
                };
                (option(label, Some(&rune.base_id)), Some(rune.name.clone()))
            }));
            self.rune_control(&slot.slot, cx).choice.set_entries(
                options,
                Some(&slot.rune),
                false,
                cx,
            );
        }
    }
}
