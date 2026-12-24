//! The cards of the steps: the method, how often to use it, its check, and the ways on.

use gpui::{
    AnyElement, AppContext, Context, Div, IntoElement, ParentElement, Styled, Window, div,
    prelude::*, px,
};
use pob_craft::plan::Go;
use pob_session::crafting::CraftingGame;
use pob_session::crafting::simulator::go_text;
use rubigo::{Button, IconName, Menu, Theme};

use super::Simulator;
use super::conditions::{entry, named};
use super::dialogs::MethodDialog;
use super::draft::{CheckOf, Draft, DraftStep, Use, Way};
use crate::widgets::form::muted;

/// Side of the art of a method.
const ART_SIDE: f32 = 32.;
/// The most steps of a plan. The menu of the ways has a line for each, and it does not scroll.
pub(super) const MAX_STEPS: usize = 20;

/// What a menu shows for a way. `last` is whether the step is the last one.
fn way_text(step: &DraftStep, way: Way, go: Option<Go>, last: bool) -> String {
    match go {
        Some(go) => go_text(go),
        None if way == Way::Blocked && step.uses != Use::UntilGoal => {
            "Go on as after a use".to_owned()
        }
        None if last => "End without success".to_owned(),
        None => go_text(Go::Next),
    }
}

/// When the item takes a way.
const fn way_label(step: &DraftStep, way: Way) -> &'static str {
    match way {
        Way::Success if matches!(step.uses, Use::OnceThenCheck) => "If the item meets it",
        Way::Success => "Then",
        Way::Failure => "If it does not",
        Way::Blocked => "If the method cannot be used",
    }
}

impl Simulator {
    /// Asks for the method of the step at `at`, or of a new step.
    pub(in crate::tabs::craft) fn pick_method(
        &mut self,
        at: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if at.is_none() && self.desk().draft.steps.len() >= MAX_STEPS {
            return;
        }
        let (part, state) = (cx.weak_entity(), self.state.clone());
        let dialog = cx.new(|cx| {
            MethodDialog::new(
                &state,
                move |method, cx| {
                    let _ = part.update(cx, |part, cx| {
                        part.edit(
                            |draft| match at.and_then(|at| draft.steps.get_mut(at)) {
                                Some(step) => step.method = method,
                                None => draft.steps.push(DraftStep::new(method, Use::Once)),
                            },
                            cx,
                        );
                    });
                },
                window,
                cx,
            )
        });
        state.update(cx, |state, cx| state.open_dialog(dialog, cx));
    }

    /// The card of the step at `at`.
    pub(super) fn render_step(
        &self,
        at: usize,
        draft: &Draft,
        game: &CraftingGame,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let step = draft.steps.get(at)?;
        let cost = game.engine().cost(&step.method);
        let art = cost.first().map(|line| line.base_id.as_str());
        let art = self
            .state
            .read(cx)
            .art()
            .draw(art, ART_SIDE, IconName::Hammer, window, cx);
        let name = game
            .method_name(&step.method)
            .unwrap_or_else(|| "A method that the game data no longer has".to_owned());
        let count = draft.steps.len();
        let check = step
            .uses
            .has_check()
            .then(|| Self::render_check(CheckOf::Step(at), &step.check, game, cx).pl(px(12.)));
        let ways: Vec<Div> = step
            .ways()
            .iter()
            .map(|&way| render_way(at, step, way, count, cx))
            .collect();
        let theme = Theme::get(cx);
        let card = div()
            .debug_selector(move || format!("craft-sim-step-{at}"))
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(10.))
            .rounded(theme.border.radius)
            .border(theme.border.width)
            .border_color(theme.colors.hairline)
            .bg(theme.colors.background)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(art)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_weight(theme.text.section_weight)
                            .child(format!("{}. {name}", at + 1)),
                    )
                    .children(step_buttons(at, count, cx)),
            )
            .child(div().flex().child(render_use(at, step, cx)))
            .children(check)
            .children(ways);
        Some(card.into_any_element())
    }
}

/// The buttons that change the method, the place, and the being of the step at `at`.
fn step_buttons(at: usize, count: usize, cx: &Context<Simulator>) -> [Button; 4] {
    let button = |name: &str, label: &'static str, icon| {
        Button::new(format!("craft-sim-step-{at}-{name}"), label)
            .icon_only(icon)
            .compact()
    };
    [
        button("method", "Choose another method", IconName::Pencil).on_click(
            cx.listener(move |part, _, window, cx| part.pick_method(Some(at), window, cx)),
        ),
        button("up", "Move the step up", IconName::ChevronUp)
            .disabled(at == 0)
            .on_click(cx.listener(move |part, _, _, cx| {
                part.edit(|draft| draft.swap_with_next(at.saturating_sub(1)), cx);
            })),
        button("down", "Move the step down", IconName::ChevronDown)
            .disabled(at + 1 == count)
            .on_click(cx.listener(move |part, _, _, cx| {
                part.edit(|draft| draft.swap_with_next(at), cx);
            })),
        button("remove", "Remove the step", IconName::Trash2).on_click(
            cx.listener(move |part, _, _, cx| part.edit(|draft| draft.remove_step(at), cx)),
        ),
    ]
}

/// The choice of how often the step uses its method.
fn render_use(at: usize, step: &DraftStep, cx: &Context<Simulator>) -> Div {
    let (part, own) = (cx.weak_entity(), step.uses);
    let id = format!("craft-sim-step-{at}-uses");
    let menu = Menu::new(id.clone(), own.text(), move |_, _| {
        let choices = Use::ALL.into_iter();
        choices
            .map(|uses| {
                entry(uses.text(), &part, move |part, _, cx| {
                    let change = |draft: &mut Draft| {
                        if let Some(step) = draft.steps.get_mut(at) {
                            step.uses = uses;
                        }
                    };
                    part.edit(change, cx);
                })
                .checked(uses == own)
            })
            .collect()
    });
    named(id, menu)
}

/// The choice of where `way` goes.
fn render_way(at: usize, step: &DraftStep, way: Way, count: usize, cx: &Context<Simulator>) -> Div {
    let last = at + 1 == count;
    let name = match way {
        Way::Success => "success",
        Way::Failure => "failure",
        Way::Blocked => "blocked",
    };
    let id = format!("craft-sim-step-{at}-{name}");
    let (part, own, go) = (cx.weak_entity(), step.clone(), step.go(way));
    let menu = Menu::new(id.clone(), way_text(step, way, go, last), move |_, _| {
        let steps = (0..count).map(|step| Some(Go::Step(step)));
        let ends = [Go::Restart, Go::Finish, Go::GiveUp].map(Some);
        std::iter::once(None)
            .chain(steps)
            .chain(ends)
            .map(|choice| {
                entry(
                    way_text(&own, way, choice, last),
                    &part,
                    move |part, _, cx| {
                        let change = |draft: &mut Draft| {
                            if let Some(step) = draft.steps.get_mut(at) {
                                step.set_go(way, choice);
                            }
                        };
                        part.edit(change, cx);
                    },
                )
                .checked(choice == go)
            })
            .collect()
    });
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(8.))
        .gap_y(px(4.))
        .child(muted(way_label(step, way), cx))
        .child(named(id, menu))
}
