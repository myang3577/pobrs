//! The modifiers of the item by side: the tier, the lines, a slider for each value, a lock for a
//! fractured modifier, and a button that removes it.

use std::collections::BTreeMap;

use gpui::{
    AnyElement, AppContext, Context, Div, Entity, IntoElement, ParentElement, SharedString, Styled,
    Subscription, div, prelude::*, px,
};
use pob_craft::item::ModKind;
use pob_craft::pool::Slot;
use pob_session::crafting::bench::ModRow;
use rubigo::{Button, Chip, IconName, Slider, SliderEvent, TextTooltip, Theme};

use super::ItemHeader;
use super::pickers::open_mod_picker;
use crate::tabs::craft::shared::mod_picker::side_name;
use crate::widgets::colors;
use crate::widgets::form::muted;

/// Width of a value slider.
const SLIDER_WIDTH: f32 = 180.;

/// The sliders of the values, by the position of the modifier and of the value in it.
#[derive(Default)]
pub(super) struct RollSliders(BTreeMap<(usize, usize), (Entity<Slider>, Subscription)>);

impl ItemHeader {
    /// Makes a slider for each value of `mods` and shows the values.
    pub(super) fn sync_sliders(&mut self, mods: &[ModRow], locked: bool, cx: &mut Context<Self>) {
        let values = mods.iter().enumerate().flat_map(|(at, row)| {
            let rolls = row.rolls.iter().enumerate();
            rolls.map(move |(value, &roll)| ((at, value), roll))
        });
        let values: BTreeMap<(usize, usize), f64> = values.collect();
        self.sliders.0.retain(|key, _| values.contains_key(key));
        for (key, roll) in values {
            let (slider, _) = self
                .sliders
                .0
                .entry(key)
                .or_insert_with(|| Self::new_slider(key, cx));
            slider.update(cx, |slider, cx| {
                slider.set_value(roll, cx);
                slider.set_disabled(locked, cx);
            });
        }
    }

    fn new_slider(
        (at, value): (usize, usize),
        cx: &mut Context<Self>,
    ) -> (Entity<Slider>, Subscription) {
        let slider = cx.new(|cx| {
            let id = SharedString::from(format!("craft-roll-{at}-{value}"));
            Slider::new(id, 0., 1., 0.01, 0., cx)
                .width(px(SLIDER_WIDTH))
                .aria_label(format!("Value {} of modifier {}", value + 1, at + 1))
        });
        let subscription = cx.subscribe(&slider, move |header, _, event, cx| {
            if let SliderEvent::Change(roll) = *event {
                header.state.update(cx, |state, cx| {
                    state.change(|bench| bench.set_roll(at, value, roll), cx);
                });
            }
        });
        (slider, subscription)
    }

    pub(super) fn render_mods(&self, cx: &Context<Self>) -> Option<Div> {
        let bench = self.state.read(cx).bench()?;
        let locked = bench.choice().is_some();
        let rows = bench.mods();
        let implicits: Vec<String> = bench
            .item()
            .implicits
            .iter()
            .map(|&affix| bench.game().affix_text(affix))
            .collect();
        let sides = Slot::ALL.map(|slot| {
            let rows: Vec<_> = rows
                .iter()
                .enumerate()
                .filter(|(_, row)| row.slot == slot)
                .map(|(at, row)| self.render_mod(at, row, locked, cx))
                .collect();
            let limit = bench.game().engine().slot_limit(bench.item(), slot);
            let count = rows.len();
            div()
                .debug_selector(move || {
                    format!("craft-side-{slot:?}-{count}-of-{limit}").to_lowercase()
                })
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(muted(
                    format!("{} {count} of {limit}", side_name(Some(slot))),
                    cx,
                ))
                .children(rows)
        });
        let mods = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .children((!implicits.is_empty()).then(|| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(muted(side_name(None), cx))
                    .children(implicits)
            }))
            .children(sides)
            .child(
                div().flex().child(
                    Button::new("craft-add-mod", "Add modifier")
                        .icon(IconName::Plus)
                        .compact()
                        .disabled(locked)
                        .on_click(cx.listener(|header, _, window, cx| {
                            open_mod_picker(&header.state, window, cx);
                        })),
                ),
            );
        Some(mods)
    }

    fn render_mod(
        &self,
        at: usize,
        row: &ModRow,
        locked: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = Theme::get(cx);
        let sliders = (0..row.rolls.len())
            .filter_map(|value| Some(self.sliders.0.get(&(at, value))?.0.clone()))
            .collect::<Vec<_>>();
        let ranges: SharedString = format!("{}\n{}", row.name, row.ranges.join("\n")).into();
        div()
            .debug_selector(move || format!("craft-mod-{at}"))
            .flex()
            .items_start()
            .gap(px(8.))
            .px(px(8.))
            .py(px(6.))
            .rounded(theme.border.radius)
            .bg(theme.colors.background)
            .child(
                div()
                    .id(("craft-mod-text", at))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .children(row.lines.iter().cloned())
                    .children(sliders)
                    .when(!row.ranges.is_empty(), |text| {
                        text.tooltip(move |_, cx| cx.new(|_| TextTooltip(ranges.clone())).into())
                    }),
            )
            .child(self.render_mod_side(at, row, locked, cx))
    }

    /// The tier, the kind, and the buttons of a modifier.
    fn render_mod_side(
        &self,
        at: usize,
        row: &ModRow,
        locked: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = Theme::get(cx);
        let kind = match row.kind {
            Some(ModKind::Crafted) => Some("Crafted"),
            Some(ModKind::Desecrated) => Some("Desecrated"),
            Some(ModKind::Rolled) | None => None,
        };
        let tier = row.tier.map(|(tier, count)| format!("T{tier}/{count}"));
        let chips = tier.into_iter().chain(kind.map(str::to_owned));
        let fractured = row.fractured;
        let (lock, label) = if fractured {
            (IconName::Lock, "Fractured: no method can change it")
        } else {
            (IconName::LockOpen, "Mark as fractured")
        };
        let state = self.state.downgrade();
        let remove_state = state.clone();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .items_end()
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .gap(px(4.))
                    .children(chips.map(|text| Chip::new(text).bg(theme.colors.raised))),
            )
            .child(
                div()
                    .flex()
                    .gap(px(2.))
                    .when(row.affix.is_some(), |buttons| {
                        let button = Button::new(format!("craft-fracture-{at}"), label)
                            .icon_only(lock)
                            .compact()
                            .pressed(fractured)
                            .disabled(locked)
                            .on_click(move |_, _, cx| {
                                let _ = state.update(cx, |state, cx| {
                                    state.change(|bench| bench.set_fractured(at, !fractured), cx)
                                });
                            });
                        buttons.child(button)
                    })
                    .child(
                        Button::new(format!("craft-remove-{at}"), "Remove modifier")
                            .icon_only(IconName::X)
                            .compact()
                            .disabled(locked)
                            .text_color(colors::danger())
                            .on_click(move |_, _, cx| {
                                let _ = remove_state.update(cx, |state, cx| {
                                    state.change(|bench| bench.remove_mod(at), cx)
                                });
                            }),
                    ),
            )
            .into_any_element()
    }
}
