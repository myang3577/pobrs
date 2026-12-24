//! The plan panel: the start item, the goal, the steps, and the saved plans.

use std::sync::Arc;

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, SharedString, Styled, Window, div, px,
};
use pob_session::crafting::CraftingGame;
use pob_session::crafting::bench::CraftingBench;
use pob_session::crafting::saved::SavedPlan;
use rubigo::{Button, IconName, Menu, Panel, Theme};

use super::Simulator;
use super::check::rarity_text;
use super::conditions::{entry, named};
use super::draft::{CheckOf, Draft};
use super::steps::MAX_STEPS;
use crate::tabs::craft::craft_hue;
use crate::tabs::craft::header::warning;
use crate::widgets::form::muted;

/// The saved plan that the user opened or saved last.
pub(super) struct OpenedPlan {
    pub(super) name: String,
    /// The plan as it was then.
    draft: Draft,
    /// The base of its start item, by its position in the game data.
    base: u32,
    /// What the game data no longer has.
    gone: Vec<String>,
}

impl Simulator {
    /// Whether the plan has changes that no saved plan has.
    pub(super) fn has_changes(&mut self) -> bool {
        let desk = self.desk();
        let opened = desk.opened.as_ref();
        opened.map_or_else(
            || desk.draft != Draft::default(),
            |opened| opened.draft != desk.draft,
        )
    }

    fn set_plan(&mut self, draft: Draft, opened: Option<OpenedPlan>, cx: &mut Context<Self>) {
        let desk = self.desk();
        desk.draft = draft;
        desk.opened = opened;
        self.shows_result = false;
        self.show_fields(cx);
        self.refresh(cx);
    }

    /// Starts an empty plan.
    pub(super) fn clear_plan(&mut self, cx: &mut Context<Self>) {
        self.set_plan(Draft::default(), None, cx);
    }

    /// Opens the saved plan `name`.
    pub(super) fn open_plan(&mut self, name: &str, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let saved = state.plans().iter().find(|plan| plan.name == name);
        let restored = saved
            .zip(state.workbench())
            .map(|(saved, workbench)| saved.restore(&workbench.game));
        match restored {
            Some(Ok(restored)) => {
                let base = restored.plan.start.base;
                let draft = Draft::of(restored.plan);
                let opened = OpenedPlan {
                    name: name.to_owned(),
                    draft: draft.clone(),
                    base,
                    gone: restored.gone,
                };
                self.set_plan(draft, Some(opened), cx);
            }
            Some(Err(error)) => {
                self.state
                    .update(cx, |state, cx| state.show_error(error.to_string(), cx));
            }
            None => {}
        }
    }

    /// Saves the plan as `name`, in place of a saved plan with this name.
    pub(super) fn save_as(&mut self, name: String, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let Some(bench) = state.bench() else {
            return;
        };
        let (game, start) = (Arc::clone(bench.game()), bench.item().clone());
        let base = start.base;
        let draft = self.desk().draft.clone();
        let saved = SavedPlan::new(&game, name.clone(), draft.plan(start));
        let gone = self
            .desk()
            .opened
            .take()
            .map_or_default(|opened| opened.gone);
        self.desk().opened = Some(OpenedPlan {
            name,
            draft,
            base,
            gone,
        });
        self.state.update(cx, |state, cx| {
            state.change_saved(
                move |crafting| {
                    let plans = &mut crafting.plans;
                    match plans.iter_mut().find(|plan| plan.name == saved.name) {
                        Some(plan) => *plan = saved.clone(),
                        None => plans.push(saved.clone()),
                    }
                },
                cx,
            );
        });
        cx.notify();
    }

    /// Gives the open saved plan another name, which no other saved plan has.
    pub(super) fn rename(&mut self, name: String, cx: &mut Context<Self>) {
        let Some(old) = self.desk().opened.as_ref().map(|own| own.name.clone()) else {
            return;
        };
        if old == name {
            return;
        }
        let plans = self.state.read(cx).plans();
        let has = |name: &str| plans.iter().any(|plan| plan.name == name);
        let error = if !has(&old) {
            // The steps stay on the page as a plan that is not saved.
            self.desk().opened = None;
            Some(format!(
                "The saved plan “{old}” is gone. Save the plan again."
            ))
        } else if has(&name) {
            Some(format!("Another saved plan has the name “{name}”."))
        } else {
            None
        };
        if let Some(error) = error {
            self.state
                .update(cx, |state, cx| state.show_error(error, cx));
            cx.notify();
            return;
        }
        if let Some(opened) = &mut self.desk().opened {
            opened.name.clone_from(&name);
        }
        self.state.update(cx, |state, cx| {
            state.change_saved(
                move |crafting| {
                    let plans = &mut crafting.plans;
                    let taken = plans.iter().any(|plan| plan.name == name);
                    let plan = plans.iter_mut().find(|plan| plan.name == old);
                    if let Some(plan) = plan.filter(|_| !taken) {
                        plan.name.clone_from(&name);
                    }
                },
                cx,
            );
        });
        cx.notify();
    }

    /// Deletes the open saved plan. Its steps stay on the page.
    pub(super) fn delete(&mut self, cx: &mut Context<Self>) {
        let Some(opened) = self.desk().opened.take() else {
            return;
        };
        self.state.update(cx, |state, cx| {
            state.change_saved(
                move |crafting| crafting.plans.retain(|plan| plan.name != opened.name),
                cx,
            );
        });
        cx.notify();
    }

    /// Makes a plan from the last methods of the history. The item goes back to the one before
    /// them, because the plan starts with it.
    fn start_from_history(&mut self, cx: &mut Context<Self>) {
        let bench = self.state.read(cx).bench();
        let Some((first, methods)) = bench.map(CraftingBench::last_methods) else {
            return;
        };
        self.state.update(cx, |state, cx| {
            state.move_history(|bench| bench.go_to(first), cx);
        });
        self.edit(|draft| draft.add_methods(methods), cx);
    }

    /// The menu of the saved plans.
    fn render_plans(&mut self, cx: &Context<Self>) -> Div {
        let empty = self.desk().draft.steps.is_empty();
        let has_name = self.desk().opened.is_some();
        let state = self.state.clone();
        let part = cx.weak_entity();
        let menu = Menu::new("craft-sim-plans", "Plans", move |_, cx| {
            let has_plans = state.read(cx).has_saved_plans(cx);
            vec![
                entry("New plan", &part, |part, _, cx| part.start_new(cx)).icon(IconName::Plus),
                entry("Open…", &part, Self::ask_open)
                    .icon(IconName::FolderOpen)
                    .disabled(!has_plans),
                entry("Save", &part, Self::save)
                    .icon(IconName::Save)
                    .disabled(empty),
                entry("Save as…", &part, Self::ask_save_name).disabled(empty),
                entry("Rename…", &part, Self::ask_new_name)
                    .icon(IconName::Pencil)
                    .disabled(!has_name),
                entry("Delete…", &part, |part, _, cx| part.ask_delete(cx))
                    .icon(IconName::Trash2)
                    .danger()
                    .disabled(!has_name),
            ]
        });
        named("craft-sim-plans".to_owned(), menu)
    }

    /// What the user must know about the opened plan.
    fn render_opened(&mut self, game: &CraftingGame, cx: &Context<Self>) -> Vec<Div> {
        let bench_base = self.state.read(cx).bench().map(|bench| bench.item().base);
        let Some(opened) = &self.desk().opened else {
            return Vec::new();
        };
        let mut lines = Vec::new();
        if !opened.gone.is_empty() {
            let text = format!(
                "The game data no longer has these entries of the plan: {}",
                opened.gone.join("; ")
            );
            lines.push(warning("craft-sim-gone", text.into(), cx));
        }
        let base = opened.base;
        let def = game.engine().base(base).map(|base| &base.def.name);
        if let Some(name) = def.filter(|_| bench_base != Some(base)) {
            let text = format!("This plan was saved with the base {name}.");
            let button = Button::new("craft-sim-use-base", format!("Use {name}"))
                .compact()
                .on_click(cx.listener(move |part, _, _, cx| {
                    part.state
                        .update(cx, |state, cx| state.choose_base(base, cx));
                }));
            lines.push(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(warning("craft-sim-other-base", text.into(), cx))
                    .child(button),
            );
        }
        lines
    }

    /// The two ways to start an empty plan.
    fn render_empty(&self, cx: &Context<Self>) -> Div {
        let bench = self.state.read(cx).bench();
        let methods = bench.map_or_default(|bench| bench.last_methods().1);
        let count = methods.len();
        let mut draft = Draft::default();
        draft.add_methods(methods);
        let history = (count > 0).then(|| {
            let label = if count == 1 {
                "Start from the last step of the history".to_owned()
            } else {
                format!("Start from the last {count} steps of the history")
            };
            let button = Button::new("craft-sim-from-history", label)
                .icon(IconName::History)
                .disabled(draft.steps.len() > MAX_STEPS)
                .on_click(cx.listener(|part, _, _, cx| part.start_from_history(cx)));
            if draft.steps.len() > MAX_STEPS {
                button.tooltip(format!("A plan has at most {MAX_STEPS} steps."))
            } else {
                button.tooltip(
                    "The item goes back to the one before these steps. Redo brings it back.",
                )
            }
        });
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(muted(
                "A plan has steps. Each step uses one crafting method on the item.",
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(add_step_button(true, cx))
                    .children(history),
            )
    }

    pub(super) fn render_plan(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some((game, start)) = self.state.read(cx).bench().map(|bench| {
            let item = bench.item();
            let start = format!(
                "Starts with the item on the bench: {}, {}, item level {}, {}.",
                bench.game().base_name(item),
                rarity_text(item.rarity),
                item.item_level,
                match item.mods.len() {
                    0 => "no modifiers".to_owned(),
                    1 => "1 modifier".to_owned(),
                    count => format!("{count} modifiers"),
                }
            );
            (Arc::clone(bench.game()), start)
        }) else {
            return div().into_any_element();
        };
        let changed = self.has_changes();
        let title: SharedString = match (&self.desk().opened, changed) {
            (Some(opened), false) => opened.name.clone().into(),
            (Some(opened), true) => format!("{} (changed)", opened.name).into(),
            (None, _) => "Plan".into(),
        };
        let opened = self.render_opened(&game, cx);
        let plans = self.render_plans(cx);
        let draft = self.desk().draft.clone();
        let steps: Vec<AnyElement> = (0..draft.steps.len())
            .filter_map(|at| self.render_step(at, &draft, &game, window, cx))
            .collect();
        let steps = if steps.is_empty() {
            self.render_empty(cx)
        } else {
            let add = add_step_button(false, cx).disabled(steps.len() >= MAX_STEPS);
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .children(steps)
                .child(div().flex().child(add))
        };
        let goal = Self::render_check(CheckOf::Goal, &draft.goal, &game, cx);
        Panel::new(title)
            .icon(IconName::ListTree, craft_hue())
            .action(plans)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(muted(start, cx))
                    .children(opened)
                    .child(section("Goal", goal, cx))
                    .child(section("Steps", steps, cx)),
            )
            .into_any_element()
    }
}

fn add_step_button(primary: bool, cx: &Context<Simulator>) -> Button {
    let button = Button::new("craft-sim-add-step", "Add a step")
        .icon(IconName::Plus)
        .on_click(cx.listener(|part, _, window, cx| part.pick_method(None, window, cx)));
    if primary { button.primary() } else { button }
}

/// `content` below a title.
pub(super) fn section(
    title: &'static str,
    content: impl IntoElement,
    cx: &Context<Simulator>,
) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(div().font_weight(theme.text.section_weight).child(title))
        .child(content)
}
