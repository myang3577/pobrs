//! The goal panel: the wanted and unwanted modifiers, how many the item needs, and the button that
//! starts the calculation.

use gpui::{
    AnyElement, AppContext, Context, Div, IntoElement, ParentElement, SharedString, Styled,
    WeakEntity, Window, div, prelude::*, px,
};
use pob_core::Game;
use pob_session::crafting::calculator::TargetGroup;
use rubigo::{
    Button, Checkbox, IconName, Menu, MenuItem, Panel, ScrollArea, ScrollAxes, Scrollbar, Theme,
};

use super::goal::{GoalMod, Side};
use super::{Calculator, GAP};
use crate::tabs::craft::craft_hue;
use crate::tabs::craft::header::warning;
use crate::tabs::craft::shared::mod_picker::{ModPicker, group_rows, side_name};
use crate::tabs::craft::shared::pick_list::{PickDialog, PickList};
use crate::tabs::craft::state::CraftState;
use crate::widgets::colors;
use crate::widgets::form::muted;

/// Width of the field with the number of needed modifiers and its step buttons.
const NEEDED_WIDTH: f32 = 96.;

impl Side {
    const fn id(self) -> &'static str {
        match self {
            Self::Wanted => "wanted",
            Self::Unwanted => "unwanted",
        }
    }
}

impl Calculator {
    /// The panel. The two lists are side by side when it is `wide`.
    pub(super) fn render_goal(&self, wide: bool, cx: &Context<Self>) -> Panel {
        let lists = div()
            .flex()
            .gap(px(GAP))
            .when(!wide, Styled::flex_col)
            .child(self.render_side(Side::Wanted, cx))
            .child(self.render_side(Side::Unwanted, cx));
        Panel::new("Goal")
            .icon(IconName::Target, craft_hue())
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .scroll_area(
                                "craft-goal-scroll",
                                ScrollAxes::Vertical,
                                &self.goal_scroll,
                            )
                            .min_h_0()
                            .child(lists),
                    )
                    .child(
                        Scrollbar::vertical("craft-goal-y", &self.goal_scroll)
                            .overlay()
                            .auto_hide(),
                    ),
            )
            .child(self.render_run(wide, cx))
    }

    fn render_side(&self, side: Side, cx: &Context<Self>) -> Div {
        let goal = self.goal(cx);
        let mods = goal.mods(side);
        let rows: Vec<AnyElement> = mods
            .iter()
            .enumerate()
            .map(|(at, own)| self.render_mod(side, at, own, cx))
            .collect();
        let (title, help) = match side {
            Side::Wanted => ("Wanted modifiers", "Add the modifiers that the item needs."),
            Side::Unwanted => (
                "Unwanted modifiers",
                "A result with one of them is not a success.",
            ),
        };
        let empty = rows.is_empty();
        let needed = (side == Side::Wanted && mods.len() > 1).then(|| {
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child("At least")
                .child(
                    div()
                        .debug_selector(|| "craft-goal-needed".to_owned())
                        .w(px(NEEDED_WIDTH))
                        .child(self.needed.clone()),
                )
                .child(format!("of these {}", mods.len()))
        });
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(title)
                    .child(
                        Button::new(format!("craft-goal-add-{}", side.id()), "Add")
                            .aria_label(format!("Add to the {}", title.to_lowercase()))
                            .icon(IconName::Plus)
                            .compact()
                            .disabled(self.groups.is_none())
                            .on_click(cx.listener(move |part, _, window, cx| match side {
                                Side::Wanted => part.add_wanted(window, cx),
                                Side::Unwanted => part.add_unwanted(window, cx),
                            })),
                    ),
            )
            .children(needed)
            .when(empty, |list| list.child(muted(help, cx)))
            .children(rows)
    }

    fn render_mod(&self, side: Side, at: usize, own: &GoalMod, cx: &Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        let groups = self.groups.as_deref();
        let found = groups.map(|groups| own.find(groups));
        let detail: SharedString = match (side, found) {
            (_, None) => "Loading…".into(),
            (_, Some(None)) => "No method can put it on this item".into(),
            (Side::Wanted, Some(Some((group, lowest)))) if group.tiers.len() > 1 => {
                let better = if lowest > 0 { " or better" } else { "" };
                format!("{}, tier {}{better}", side_word(own), lowest + 1).into()
            }
            (Side::Unwanted, Some(Some((group, _)))) if group.tiers.len() > 1 => {
                format!("{}, all tiers", side_word(own)).into()
            }
            (_, Some(Some(_))) => side_word(own).into(),
        };
        let missing = matches!(found, Some(None));
        // The values say more than the text without numbers.
        let title = match side {
            Side::Wanted => own.lowest.join(", "),
            Side::Unwanted => own.text.clone(),
        };
        let tiers = found
            .flatten()
            .filter(|(group, _)| side == Side::Wanted && group.tiers.len() > 1)
            .map(|(group, lowest)| Self::render_tiers(at, group, lowest, cx));
        div()
            .debug_selector(move || format!("craft-goal-{}-{at}", side.id()))
            .flex()
            .items_center()
            .gap(px(6.))
            .pl(px(10.))
            .pr(px(6.))
            .py(px(5.))
            .rounded(theme.border.radius)
            .bg(theme.colors.background)
            .child(
                div().flex_1().min_w_0().child(title).child(
                    div()
                        .text_size(theme.text.small)
                        .text_color(if missing {
                            colors::warn()
                        } else {
                            theme.colors.text_muted
                        })
                        .child(detail),
                ),
            )
            .children(tiers)
            .child(
                Button::new(format!("craft-goal-remove-{}-{at}", side.id()), "Remove")
                    .icon_only(IconName::X)
                    .compact()
                    .on_click(cx.listener(move |part, _, _, cx| {
                        part.change_goal(|goal| goal.remove(side, at), cx);
                    })),
            )
            .into_any_element()
    }

    /// The menu with the lowest tier of the wanted modifier at `at`.
    fn render_tiers(at: usize, group: &TargetGroup, lowest: usize, cx: &Context<Self>) -> Menu {
        let part = cx.entity().downgrade();
        let choices: Vec<_> = (0..group.tiers.len())
            .filter_map(|tier| Some((tier, GoalMod::new(group, tier)?)))
            .collect();
        Menu::new(format!("craft-goal-tier-{at}"), "Tier", move |_, _| {
            choices
                .iter()
                .map(|(tier, own)| {
                    let label = format!("Tier {}: {}", tier + 1, own.lowest.join(", "));
                    let (part, own) = (part.clone(), own.clone());
                    MenuItem::action(label, move |_, cx| {
                        let own = own.clone();
                        let _ = part.update(cx, |part, cx| {
                            part.change_goal(|goal| goal.set(Side::Wanted, own), cx);
                        });
                    })
                    .checked(*tier == lowest)
                })
                .collect()
        })
        .compact()
    }

    /// The combined methods, and the button that starts or stops the calculation.
    fn render_run(&self, wide: bool, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let label = match self.state.read(cx).game() {
            Game::Poe1 => "Also try pairs of fossils",
            Game::Poe2 => "Also try each method with one omen",
        };
        let combined = Checkbox::new("craft-odds-combined", label, self.combined).on_change(
            cx.listener(|part, on: &bool, _, cx| {
                part.combined = *on;
                part.sync(cx);
            }),
        );
        let button = if self.running.is_some() {
            Button::new("craft-odds-cancel", "Cancel")
                .icon(IconName::X)
                .on_click(cx.listener(|part, _, _, cx| part.cancel(cx)))
        } else {
            Button::new("craft-odds-run", "Calculate")
                .icon(IconName::Calculator)
                .primary()
                .disabled(self.groups.is_none() || self.goal(cx).is_empty())
                .on_click(cx.listener(|part, _, _, cx| part.calculate(cx)))
        };
        let error = self.error.clone();
        div()
            .flex_none()
            .mt(px(10.))
            .pt(px(10.))
            .border_t(theme.border.width)
            .border_color(theme.colors.hairline)
            .flex()
            .gap(px(10.))
            .map(|row| {
                if wide {
                    row.items_center().justify_between()
                } else {
                    row.flex_col()
                }
            })
            .child(
                div()
                    .debug_selector(|| "craft-odds-combined".to_owned())
                    .child(combined),
            )
            .children(error.map(|error| warning("craft-odds-error", error.into(), cx)))
            .child(button)
    }

    fn add_wanted(&self, window: &mut Window, cx: &mut Context<Self>) {
        let part = cx.entity().downgrade();
        let dialog = cx.new(|cx| {
            ModPicker::new(
                (
                    "Add a wanted modifier",
                    "Click the lowest tier that is good enough.",
                ),
                &self.state,
                |_| true,
                move |_, group, tier, cx| add_later(&part, Side::Wanted, group, tier, cx),
                window,
                cx,
            )
        });
        self.state
            .update(cx, |state, cx| state.open_dialog(dialog, cx));
    }

    fn add_unwanted(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(groups) = self.groups.clone() else {
            return;
        };
        let part = cx.entity().downgrade();
        let art = self.state.read(cx).art();
        let rows = group_rows(&groups, |_| true);
        let picks = cx.new(|cx| PickList::new("craft-unwanted", art, rows, window, cx));
        let owner = self.state.downgrade();
        let on_pick = move |_: &mut _, key: usize, cx: &mut Context<_>| {
            if let Some(group) = groups.get(key) {
                // An unwanted modifier has all of its tiers.
                let lowest = group.tiers.len() - 1;
                add_later(&part, Side::Unwanted, group, lowest, cx);
            }
        };
        let title = "Add an unwanted modifier";
        let dialog = cx.new(|cx| PickDialog::new(title, picks, owner, on_pick, cx));
        self.state
            .update(cx, |state, cx| state.open_dialog(dialog, cx));
    }
}

/// Adds the tier at `lowest` of `group` to the goal when the update of the shared state ends,
/// because the part reads that state.
fn add_later(
    part: &WeakEntity<Calculator>,
    side: Side,
    group: &TargetGroup,
    lowest: usize,
    cx: &mut Context<CraftState>,
) {
    let part = part.clone();
    if let Some(own) = GoalMod::new(group, lowest) {
        cx.defer(move |cx| {
            let _ = part.update(cx, |part, cx| {
                part.change_goal(|goal| goal.set(side, own), cx);
            });
        });
    }
}

/// The side of the modifier in one word.
fn side_word(own: &GoalMod) -> &'static str {
    match own.slot {
        Some(_) => side_name(own.slot).trim_end_matches("es"),
        None => "Implicit",
    }
}
