//! The assumptions: how often a new magic or rare item has each number of modifiers. The game
//! client does not hold it.

use gpui::{
    AppContext, Context, Div, Entity, ParentElement, Styled, Subscription, Window, div, prelude::*,
    px,
};
use pob_craft::method::Assumptions;
use pob_craft::step::CountChances;
use pob_session::crafting::text;
use rubigo::{Button, IconName, NumberField, NumberFieldEvent, Theme};

use super::PricesDialog;
use crate::tabs::craft::state::CraftState;
use crate::widgets::form::muted;

/// The greatest relative chance of a count.
const MAX_CHANCE: f64 = 1000.;
/// Width of a field.
const FIELD_WIDTH: f32 = 58.;

/// Width of the label of a rarity.
const LABEL_WIDTH: f32 = 220.;
/// Width of the space for one count: its number, its field, and its share.
const COUNT_WIDTH: f32 = 140.;

/// The rarity that an assumption is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rarity {
    Magic,
    Rare,
}

impl Rarity {
    const fn label(self) -> &'static str {
        match self {
            Self::Magic => "Modifiers of a new magic item",
            Self::Rare => "Modifiers of a new rare item",
        }
    }

    const fn of(self, assumptions: &Assumptions) -> &CountChances {
        match self {
            Self::Magic => &assumptions.magic_mods,
            Self::Rare => &assumptions.rare_mods,
        }
    }

    const fn of_mut(self, assumptions: &mut Assumptions) -> &mut CountChances {
        match self {
            Self::Magic => &mut assumptions.magic_mods,
            Self::Rare => &mut assumptions.rare_mods,
        }
    }

    /// Sets the chance of `count` modifiers. It changes nothing when no count keeps a chance above
    /// 0. Returns whether one does.
    fn set_chance(self, assumptions: &mut Assumptions, count: u8, chance: u32) -> bool {
        let chances = &mut self.of_mut(assumptions).0;
        let others = |(own, chance): &(u8, u32)| *own != count && *chance > 0;
        if chance == 0 && !chances.iter().any(others) {
            return false;
        }
        if let Some(own) = chances.iter_mut().find(|(own, _)| *own == count) {
            own.1 = chance;
        }
        true
    }
}

/// The field for one number of modifiers.
struct CountField {
    rarity: Rarity,
    count: u8,
    /// The part of all items that have this number of modifiers.
    share: f64,
    field: Entity<NumberField>,
    _commit: Subscription,
}

/// The fields of the dialog.
pub(super) struct AssumptionFields(Vec<CountField>);

impl AssumptionFields {
    pub(super) fn new(
        state: &Entity<CraftState>,
        window: &mut Window,
        cx: &mut Context<PricesDialog>,
    ) -> Self {
        let Some(assumptions) = state.read(cx).assumptions() else {
            return Self(Vec::new());
        };
        let counts = [Rarity::Magic, Rarity::Rare]
            .into_iter()
            .flat_map(|rarity| {
                let chances = &rarity.of(&assumptions).0;
                chances.iter().map(move |&(count, _)| (rarity, count))
            });
        let mut field = |(rarity, count): (Rarity, u8)| {
            let field = cx.new(|cx| {
                let label = format!("{}: chance of {count}", rarity.label());
                NumberField::new(None, window, cx)
                    .integer()
                    .range(0., MAX_CHANCE)
                    .compact(cx)
                    .aria_label(label, cx)
            });
            let commit = cx.subscribe(&field, move |dialog: &mut PricesDialog, _, event, cx| {
                if let NumberFieldEvent::Commit(Some(chance)) = *event {
                    dialog.set_chance(rarity, count, chance, cx);
                }
            });
            CountField {
                rarity,
                count,
                share: 0.,
                field,
                _commit: commit,
            }
        };
        Self(counts.map(&mut field).collect())
    }

    /// Shows `assumptions` in the fields.
    pub(super) fn sync(
        &mut self,
        assumptions: Option<&Assumptions>,
        cx: &mut Context<PricesDialog>,
    ) {
        let Some(assumptions) = assumptions else {
            return;
        };
        for own in &mut self.0 {
            let chances = &own.rarity.of(assumptions).0;
            let total: u32 = chances.iter().map(|(_, chance)| chance).sum();
            let chance = chances.iter().find(|(count, _)| *count == own.count);
            let chance = chance.map_or(0, |(_, chance)| *chance);
            own.share = f64::from(chance) / f64::from(total.max(1));
            own.field.update(cx, |field, cx| {
                field.set_value(Some(f64::from(chance)), cx);
            });
        }
    }

    pub(super) fn render(&self, state: &Entity<CraftState>, cx: &Context<PricesDialog>) -> Div {
        let workbench = state.read(cx).workbench();
        let changed = workbench.is_some_and(|own| own.saved.assumptions.is_some());
        let theme = Theme::get(cx);
        let row = |rarity: Rarity| {
            let fields = self.0.iter().filter(|own| own.rarity == rarity);
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(div().flex_none().w(px(LABEL_WIDTH)).child(rarity.label()))
                .children(fields.map(|own| {
                    let count = own.count;
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .w(px(COUNT_WIDTH))
                        .child(muted(count.to_string(), cx))
                        .child(
                            div()
                                .debug_selector(move || format!("craft-assumption-{count}"))
                                .w(px(FIELD_WIDTH))
                                .child(own.field.clone()),
                        )
                        .child(muted(text::percent(own.share), cx).text_size(theme.text.small))
                }))
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(8.))
            .pt(px(4.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(
                        muted(
                            "Assumptions: the game client does not hold how often a new item has \
                             each number of modifiers.",
                            cx,
                        )
                        .flex_1()
                        .min_w_0(),
                    )
                    .child(
                        Button::new("craft-assumptions-reset", "Same chance for each")
                            .icon(IconName::RotateCcw)
                            .compact()
                            .disabled(!changed)
                            .on_click(cx.listener(|dialog, _, _, cx| {
                                dialog.state.update(cx, |state, cx| {
                                    state.change_saved(|saved| saved.assumptions = None, cx);
                                });
                            })),
                    ),
            )
            .child(row(Rarity::Magic))
            .child(row(Rarity::Rare))
    }
}

impl PricesDialog {
    /// Changes the chance of `count` modifiers. One count keeps a chance above 0.
    fn set_chance(&mut self, rarity: Rarity, count: u8, chance: f64, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let Some((mut assumptions, workbench)) = state.assumptions().zip(state.workbench()) else {
            return;
        };
        let equal = workbench.game.engine().equal_assumptions();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "The field holds whole numbers from 0 to 1000."
        )]
        let chance = chance as u32;
        if !rarity.set_chance(&mut assumptions, count, chance) {
            self.sync(cx);
            return;
        }
        self.state.update(cx, |state, cx| {
            state.change_saved(
                move |saved| {
                    let own = saved.assumptions.get_or_insert_with(|| equal.clone());
                    rarity.set_chance(own, count, chance);
                },
                cx,
            );
        });
    }
}
