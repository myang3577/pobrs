//! The editor of a [`Check`]: a row for each modifier and state, and a menu that adds one.

use gpui::{
    AnyElement, App, AppContext, Context, Div, Hsla, IntoElement, ParentElement, SharedString,
    Styled, WeakEntity, Window, div, prelude::*, px,
};
use pob_craft::item::Rarity;
use pob_craft::plan::{Cmp, Condition};
use pob_craft::pool::AffixId;
use pob_craft::target::Requirement;
use pob_session::crafting::CraftingGame;
use rubigo::{Button, Icon, IconName, Menu, MenuItem};

use super::Simulator;
use super::check::{Check, lowest_text, state_choices, state_text};
use super::draft::CheckOf;
use crate::tabs::craft::shared::mod_picker::ModPicker;
use crate::widgets::colors;
use crate::widgets::form::muted;

/// Side of the icon of a row.
const ICON_SIDE: f32 = 15.;

/// An entry of a menu that changes the simulator.
pub(super) fn entry(
    label: impl Into<SharedString>,
    part: &WeakEntity<Simulator>,
    change: impl Fn(&mut Simulator, &mut Window, &mut Context<Simulator>) + 'static,
) -> MenuItem {
    let part = part.clone();
    MenuItem::action(label, move |window, cx| {
        let _ = part.update(cx, |part, cx| change(part, window, cx));
    })
}

/// `menu` with the debug selector `name`.
pub(super) fn named(name: String, menu: Menu) -> Div {
    div()
        .debug_selector(move || name.clone())
        .flex_none()
        .child(menu.compact())
}

/// Names the controls of the check at `of`.
fn check_id(of: CheckOf) -> String {
    match of {
        CheckOf::Goal => "craft-sim-goal".to_owned(),
        CheckOf::Step(at) => format!("craft-sim-step-{at}"),
    }
}

/// Whether the tiers of `affixes` have more than one text.
fn has_higher_tier(game: &CraftingGame, affixes: &[AffixId]) -> bool {
    let mut texts = affixes.iter().map(|&affix| game.affix_lines(affix));
    let first = texts.next();
    texts.any(|text| Some(text) != first)
}

impl Simulator {
    fn edit_check(&mut self, of: CheckOf, change: impl FnOnce(&mut Check), cx: &mut Context<Self>) {
        self.edit(
            |draft| {
                if let Some(check) = draft.check_mut(of) {
                    change(check);
                }
            },
            cx,
        );
    }

    /// Asks for a modifier that the item must have, or must not have.
    fn pick_modifier(
        &self,
        of: CheckOf,
        wanted: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let texts = if wanted {
            (
                "The item must have a modifier",
                "Click the lowest tier that you accept. Higher tiers count too.",
            )
        } else {
            (
                "The item must not have a modifier",
                "Click the lowest tier that you refuse. Higher tiers count too.",
            )
        };
        let part = cx.weak_entity();
        let on_pick = move |requirement: Requirement, cx: &mut App| {
            let part = part.clone();
            // The picker calls this while the state changes, and the simulator reads the state.
            cx.defer(move |cx| {
                let _ = part.update(cx, |part, cx| {
                    let add = |check: &mut Check| {
                        if wanted {
                            check.add_wanted(requirement);
                        } else {
                            check.add_unwanted(requirement);
                        }
                    };
                    part.edit_check(of, add, cx);
                });
            });
        };
        let state = self.state.clone();
        let dialog = cx.new(|cx| {
            ModPicker::new(
                texts,
                &state,
                |_| true,
                move |_, group, tier, cx| on_pick(group.requirement(tier), cx),
                window,
                cx,
            )
        });
        state.update(cx, |state, cx| state.open_dialog(dialog, cx));
    }

    /// The rows of `check` and the menu that adds a condition.
    pub(super) fn render_check(
        of: CheckOf,
        check: &Check,
        game: &CraftingGame,
        cx: &Context<Self>,
    ) -> Div {
        let id = check_id(of);
        let mut rows: Vec<AnyElement> = Vec::new();
        if check.wanted().len() > 1 {
            rows.push(render_needed(of, check, cx).into_any_element());
        }
        for (at, wanted) in check.wanted().iter().enumerate() {
            let (icon, color) = (IconName::Check, colors::ok());
            let content = modifier("Has", game, &wanted.0, cx);
            let remove = move |check: &mut Check| check.remove_wanted(at);
            let row = condition_row(format!("{id}-wanted-{at}"), icon, color, content);
            rows.push(
                row.child(remove_button(of, &format!("{id}-wanted-{at}"), remove, cx))
                    .into_any_element(),
            );
        }
        for (at, unwanted) in check.unwanted(game).into_iter().enumerate() {
            let (icon, color) = (IconName::X, colors::stat_negative());
            let content = modifier("Does not have", game, unwanted.affixes(), cx);
            let remove = move |check: &mut Check| check.remove_unwanted(&unwanted);
            let row = condition_row(format!("{id}-unwanted-{at}"), icon, color, content);
            rows.push(
                row.child(remove_button(
                    of,
                    &format!("{id}-unwanted-{at}"),
                    remove,
                    cx,
                ))
                .into_any_element(),
            );
        }
        for (at, state) in check.states().iter().enumerate() {
            let (icon, color) = (IconName::Check, colors::ok());
            let content = render_state(of, at, state, cx);
            let remove = move |check: &mut Check| check.remove_state(at);
            let row = condition_row(format!("{id}-state-{at}"), icon, color, content);
            rows.push(
                row.child(remove_button(of, &format!("{id}-state-{at}"), remove, cx))
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .children(rows)
            .child(div().flex().child(render_add(of, cx)))
    }
}

/// A row with its icon and its content.
fn condition_row(name: String, icon: IconName, color: Hsla, content: Div) -> Div {
    div()
        .debug_selector(move || name.clone())
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .flex_none()
                .child(Icon::new(icon).size(px(ICON_SIDE)).color(color)),
        )
        .child(content.flex_1().min_w_0())
}

/// The button that removes a row.
fn remove_button(
    of: CheckOf,
    row: &str,
    remove: impl Fn(&mut Check) + 'static,
    cx: &Context<Simulator>,
) -> Button {
    Button::new(format!("{row}-remove"), "Remove the condition")
        .icon_only(IconName::X)
        .compact()
        .on_click(cx.listener(move |part, _, _, cx| part.edit_check(of, &remove, cx)))
}

/// The text of the lowest tier of a modifier.
fn modifier(
    word: &'static str,
    game: &CraftingGame,
    affixes: &[AffixId],
    cx: &Context<Simulator>,
) -> Div {
    let higher = has_higher_tier(game, affixes).then(|| muted("or a higher tier", cx));
    div()
        .flex()
        .flex_wrap()
        .gap_x(px(6.))
        .child(muted(word, cx))
        .child(div().min_w_0().child(lowest_text(game, affixes)))
        .children(higher)
}

/// The choice of how many of the wanted modifiers the item needs.
fn render_needed(of: CheckOf, check: &Check, cx: &Context<Simulator>) -> Div {
    let all = check.wanted().len();
    let text = move |count: usize| {
        if count == all {
            "all of these modifiers".to_owned()
        } else {
            format!("at least {count} of these modifiers")
        }
    };
    let (part, needed) = (cx.weak_entity(), check.needed());
    let id = format!("{}-needed", check_id(of));
    let menu = Menu::new(id.clone(), text(needed), move |_, _| {
        (1..=all)
            .rev()
            .map(|count| {
                entry(text(count), &part, move |part, _, cx| {
                    part.edit_check(of, |check| check.set_needed(count), cx);
                })
                .checked(count == needed)
            })
            .collect()
    });
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(muted("Needs", cx))
        .child(named(id, menu))
}

/// A state with the choice of its value.
fn render_state(of: CheckOf, at: usize, state: &Condition, cx: &Context<Simulator>) -> Div {
    let (subject, value) = state_text(state);
    let (part, own) = (cx.weak_entity(), state.clone());
    let id = format!("{}-state-{at}-value", check_id(of));
    let menu = Menu::new(id.clone(), value, move |_, _| {
        let choices = state_choices(&own).into_iter();
        choices
            .map(|choice| {
                let checked = choice == own;
                entry(state_text(&choice).1, &part, move |part, _, cx| {
                    part.edit_check(of, |check| check.set_state(at, choice.clone()), cx);
                })
                .checked(checked)
            })
            .collect()
    });
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(muted(subject, cx))
        .child(named(id, menu))
}

/// The menu that adds a condition.
fn render_add(of: CheckOf, cx: &Context<Simulator>) -> Div {
    let part = cx.weak_entity();
    let id = format!("{}-add", check_id(of));
    let menu = Menu::new(id.clone(), "Add condition", move |_, _| {
        let modifier = |label, wanted| {
            entry(label, &part, move |part, window, cx| {
                part.pick_modifier(of, wanted, window, cx);
            })
        };
        let state = |label, state: Condition| {
            entry(label, &part, move |part, _, cx| {
                part.edit_check(of, |check| check.add_state(state.clone()), cx);
            })
        };
        vec![
            modifier("Has a modifier…", true).icon(IconName::Check),
            modifier("Does not have a modifier…", false).icon(IconName::X),
            MenuItem::separator(),
            state("Rarity", Condition::Rarity(Rarity::Rare)),
            state("Open prefixes", Condition::OpenPrefixes(Cmp::AtLeast, 1)),
            state("Open suffixes", Condition::OpenSuffixes(Cmp::AtLeast, 1)),
            state("Number of modifiers", Condition::Mods(Cmp::AtLeast, 1)),
        ]
    });
    named(id, menu)
}
