//! The modifier range section of the display item (upstream `displayItemRangeLine` and
//! `displayItemRangeSlider`): a drop-down of the modifier lines, the Foulborn check box of the
//! chosen line, and its roll slider, which applies once it is let go.

use gpui::{AppContext, Context, Div, Entity, ParentElement, Subscription};
use gpui::{Styled, px};
use pob_build::{FoulbornPatch, ItemCraftPatch, ItemRollableMod};
use pob_session::views::DisplayItemView;
use pob_session::views::items::crafting::controls::{RangeLine, range_lines, roll_percent};
use rubigo::{Checkbox, Slider, SliderEvent, Theme};

use super::ItemControls;
use super::layout::{SLIDER_WIDTH, craft_row, select};
use crate::tabs::items::hover::tagged;
use crate::tabs::items::select::choice::Choice;

/// The modifier range controls of the item.
pub(super) struct RangeControls {
    line: Choice<usize>,
    /// The chosen line, which stays while the item changes.
    chosen: usize,
    lines: Vec<RangeLine>,
    slider: Entity<Slider>,
    committed: Option<(Option<ItemRollableMod>, f64)>,
}

impl RangeControls {
    pub(super) fn new(
        subscriptions: &mut Vec<Subscription>,
        cx: &mut Context<ItemControls>,
    ) -> Self {
        let (line, line_sub) = Choice::new(
            select("modifier-line", "Modifier line", "", cx),
            |c: &ItemControls| Some(&c.ranges.line),
            |c: &mut ItemControls, chosen, cx| {
                c.ranges.chosen = chosen;
                c.resync(cx);
            },
            cx,
        );
        let slider = cx.new(|cx| {
            Slider::new("modifier-roll", 0., 100., 1., 0., cx)
                .width(px(SLIDER_WIDTH))
                .aria_label("Modifier roll")
        });
        let slider_sub = cx.subscribe(&slider, |c: &mut ItemControls, _, event, cx| {
            if let SliderEvent::Release(percent) = *event {
                c.commit_roll(percent, cx);
            }
        });
        subscriptions.extend([line_sub, slider_sub]);
        Self {
            line,
            chosen: 0,
            lines: Vec::new(),
            slider,
            committed: None,
        }
    }

    /// The chosen line.
    fn current(&self) -> Option<&RangeLine> {
        self.lines
            .get(self.chosen.min(self.lines.len().saturating_sub(1)))
    }

    /// Shows the range lines of `item`.
    pub(super) fn sync(
        controls: &mut ItemControls,
        item: &DisplayItemView,
        busy: bool,
        cx: &mut Context<ItemControls>,
    ) {
        let this = &mut controls.ranges;
        this.lines = range_lines(&item.controls.rollable_mods, &item.craft_state.foulborn);
        let index = this.chosen.min(this.lines.len().saturating_sub(1));
        let options = this
            .lines
            .iter()
            .enumerate()
            .map(|(at, line)| (line.label.clone(), at))
            .collect();
        this.line.set(options, Some(&index), false, cx);
        let target = this.current().and_then(|line| line.roll.clone());
        let percent = target.as_ref().map_or(0., |roll| roll_percent(roll.range));
        super::roll::sync(&this.slider, &mut this.committed, target, percent, busy, cx);
    }

    /// The row of the section, or nothing for an item without range lines.
    pub(super) fn render(&self, busy: bool, cx: &mut Context<ItemControls>) -> Option<Div> {
        let line = self.current()?;
        let mut row = craft_row().child(self.line.tagged(cx));
        if let Some((index, form)) = &line.foulborn {
            let (index, active) = (*index, form.active);
            row = row.child(tagged(
                "modifier-foulborn".to_owned(),
                Checkbox::new("modifier-foulborn", "Foulborn", active)
                    .label_before()
                    .text_color(Theme::get(cx).colors.text_muted)
                    .disabled(busy)
                    .on_change(cx.listener(move |c, _: &bool, _, cx| {
                        c.patch(
                            ItemCraftPatch {
                                foulborn: Some(FoulbornPatch {
                                    index,
                                    active: !active,
                                }),
                                ..ItemCraftPatch::default()
                            },
                            cx,
                        );
                    })),
            ));
        }
        if line.roll.is_some() {
            row = row.child(tagged("modifier-roll".to_owned(), self.slider.clone()));
        }
        Some(row)
    }
}

impl ItemControls {
    /// Applies the roll slider of the chosen line once it is let go at a new roll.
    fn commit_roll(&mut self, percent: f64, cx: &mut Context<Self>) {
        let Some(roll) = self.ranges.current().and_then(|line| line.roll.clone()) else {
            return;
        };
        if (roll_percent(roll.range) - percent).abs() < f64::EPSILON {
            return;
        }
        let (item_id, line_id) = (self.item_id, roll.line_id);
        self.edit(
            move |session| session.set_item_mod_range(item_id, line_id, percent / 100.),
            cx,
        );
    }
}
