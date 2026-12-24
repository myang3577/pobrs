//! The part "Simulator": the user makes a plan of crafting steps with a goal, and plays it on many
//! items. The start item of the plan is the item on the bench.

mod check;
mod conditions;
mod dialogs;
mod draft;
mod plan;
mod result;
mod run;
mod steps;

use std::collections::BTreeMap;

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, FocusHandle, IntoElement, ParentElement,
    Render, ScrollHandle, Styled, Subscription, Window, actions, div, prelude::*, px,
};
use pob_core::Game;
use pob_session::crafting::simulator::SimulatorQuery;
use rubigo::{Button, NumberField, NumberFieldEvent, ScrollArea, ScrollAxes, Scrollbar};

use self::draft::Draft;
use self::plan::OpenedPlan;
use self::run::Runner;
use super::GAP;
use super::parts::CraftPart;
use super::shared::width::MeasuredWidth;
use super::state::CraftState;
use crate::widgets::form::view_switch::view_switch;

/// Width of the part from which the result is beside the plan.
const COLUMNS_FROM: f32 = 1000.;
/// Width of the part for the first frame.
const FIRST_WIDTH: f32 = 640.;
/// The number of items of a new plan.
const DEFAULT_ITEMS: usize = 10_000;
/// The largest number of items, uses, and seeds.
const MAX_ITEMS: f64 = 1_000_000.;
const MAX_LIMIT: f64 = 1_000_000.;
const MAX_SEED: f64 = 999_999_999.;

actions!(
    craft,
    [
        /// Run the plan of the crafting simulator.
        RunCraftPlan,
        /// Stop the run of the crafting simulator.
        StopCraftPlan,
        /// Add a step to the plan of the crafting simulator.
        AddCraftPlanStep,
        /// Save the plan of the crafting simulator.
        SaveCraftPlan,
        /// Start an empty plan in the crafting simulator.
        NewCraftPlan,
    ]
);

/// The plan of one game and its last result.
struct Desk {
    draft: Draft,
    /// Number of items to simulate.
    items: usize,
    seed: u64,
    /// The saved plan that the draft came from.
    opened: Option<OpenedPlan>,
    runner: Runner,
    /// Whether the plan, the item, or the prices changed since the last result.
    stale: bool,
}

impl Default for Desk {
    fn default() -> Self {
        Self {
            draft: Draft::default(),
            items: DEFAULT_ITEMS,
            seed: 1,
            opened: None,
            runner: Runner::default(),
            stale: false,
        }
    }
}

/// The number fields of the run.
struct Fields {
    items: Entity<NumberField>,
    limit: Entity<NumberField>,
    seed: Entity<NumberField>,
}

/// The view of the part.
pub(super) struct Simulator {
    state: Entity<CraftState>,
    game: Game,
    desks: BTreeMap<Game, Desk>,
    fields: Fields,
    /// Whether a narrow part shows the result in place of the plan.
    shows_result: bool,
    /// Whether the result shows every modifier.
    shows_all_modifiers: bool,
    focus: FocusHandle,
    width: MeasuredWidth,
    plan_scroll: ScrollHandle,
    result_scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl CraftPart for Simulator {
    fn new(state: Entity<CraftState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let desk = Desk::default();
        let items = u32::try_from(desk.items).unwrap_or(u32::MAX);
        let mut field = |label, value: u32, least, most| {
            cx.new(|cx| {
                NumberField::new(Some(f64::from(value)), window, cx)
                    .integer()
                    .range(least, most)
                    .aria_label(label, cx)
            })
        };
        let fields = Fields {
            items: field("Number of items", items, 1., MAX_ITEMS),
            limit: field("Most uses for one item", desk.draft.limit, 1., MAX_LIMIT),
            seed: field("Seed", 1, 0., MAX_SEED),
        };
        let mut subscriptions = vec![cx.observe(&state, |part: &mut Self, _, cx| {
            part.follow_game(cx);
            part.refresh(cx);
        })];
        for field in [&fields.items, &fields.limit, &fields.seed] {
            subscriptions.push(cx.subscribe(field, |part, _, _: &NumberFieldEvent, cx| {
                part.read_fields(cx);
            }));
        }
        let game = state.read(cx).game();
        Self {
            state,
            game,
            desks: BTreeMap::from([(game, desk)]),
            fields,
            shows_result: false,
            shows_all_modifiers: false,
            focus: cx.focus_handle(),
            width: MeasuredWidth::default(),
            plan_scroll: ScrollHandle::new(),
            result_scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    fn focus(&self) -> Option<FocusHandle> {
        Some(self.focus.clone())
    }
}

impl Simulator {
    fn desk(&mut self) -> &mut Desk {
        self.desks.entry(self.game).or_default()
    }

    /// Shows the plan of the game of the page. The run of the other game stops, because its Cancel
    /// button does not show.
    fn follow_game(&mut self, cx: &mut Context<Self>) {
        let game = self.state.read(cx).game();
        if game != self.game {
            self.desk().runner.cancel();
            self.game = game;
            self.shows_result = false;
            self.show_fields(cx);
        }
    }

    /// Shows the numbers of the plan in the fields.
    fn show_fields(&mut self, cx: &mut Context<Self>) {
        let desk = self.desk();
        #[expect(
            clippy::cast_precision_loss,
            reason = "The fields limit the numbers to one billion."
        )]
        let (items, seed) = (desk.items as f64, desk.seed as f64);
        let limit = f64::from(desk.draft.limit);
        let fields = [
            (&self.fields.items, items),
            (&self.fields.limit, limit),
            (&self.fields.seed, seed),
        ];
        for (field, value) in fields {
            field.update(cx, |field, cx| field.set_value(Some(value), cx));
        }
    }

    /// Takes the numbers of the fields.
    fn read_fields(&mut self, cx: &mut Context<Self>) {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "The fields hold whole numbers up to one billion."
        )]
        let read = |field: &Entity<NumberField>, cx: &App| {
            field.read(cx).value().map(|value| value as u32)
        };
        let items = read(&self.fields.items, cx);
        let limit = read(&self.fields.limit, cx);
        let seed = read(&self.fields.seed, cx);
        let desk = self.desk();
        if let Some(items) = items.and_then(|items| usize::try_from(items).ok()) {
            desk.items = items;
        }
        desk.draft.limit = limit.unwrap_or(desk.draft.limit);
        desk.seed = seed.map_or(desk.seed, u64::from);
        self.refresh(cx);
    }

    /// Changes the plan.
    fn edit(&mut self, change: impl FnOnce(&mut Draft), cx: &mut Context<Self>) {
        change(&mut self.desk().draft);
        self.refresh(cx);
    }

    /// What a run plays now. `None` without an item on the bench.
    fn query(&mut self, cx: &App) -> Option<SimulatorQuery> {
        let state = self.state.read(cx);
        let bench = state.bench()?;
        let (start, assumptions) = (bench.item().clone(), bench.assumptions().clone());
        let prices = state.prices();
        let desk = self.desk();
        Some(SimulatorQuery {
            plan: desk.draft.plan(start),
            assumptions,
            prices,
            items: desk.items,
            seed: desk.seed,
        })
    }

    /// Compares the plan with the one of the last result, and draws again.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let query = self.query(cx);
        let desk = self.desk();
        desk.stale = desk
            .runner
            .outcome()
            .is_some_and(|outcome| Some(&outcome.query) != query.as_ref());
        cx.notify();
    }

    fn show_result(&mut self, shows: bool, cx: &mut Context<Self>) {
        self.shows_result = shows;
        cx.notify();
    }

    /// The buttons that choose the plan or the result in a narrow part.
    fn render_switch(&self, cx: &Context<Self>) -> Div {
        let button = |id, label, result| {
            let button = Button::new(id, label)
                .on_click(cx.listener(move |part, _, _, cx| part.show_result(result, cx)));
            (button, self.shows_result == result)
        };
        let views = [
            button("craft-sim-show-plan", "Plan", false),
            button("craft-sim-show-result", "Result", true),
        ];
        view_switch(views, cx).flex_none()
    }
}

/// `content` in an area that scrolls down.
fn scrolled(id: &'static str, scroll: &ScrollHandle, content: impl IntoElement) -> Div {
    div()
        .relative()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(
            div()
                .scroll_area(id, ScrollAxes::Vertical, scroll)
                .size_full()
                .child(content),
        )
        .child(
            Scrollbar::vertical(format!("{id}-y"), scroll)
                .overlay()
                .auto_hide(),
        )
}

impl Render for Simulator {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let columns = self.width.get(FIRST_WIDTH) >= COLUMNS_FROM;
        let mut views: Vec<AnyElement> = Vec::new();
        if columns || !self.shows_result {
            let plan = self.render_plan(window, cx);
            views.push(scrolled("craft-sim-plan", &self.plan_scroll, plan).into_any_element());
        }
        if columns || self.shows_result {
            let result = self.render_result(window, cx);
            views
                .push(scrolled("craft-sim-result", &self.result_scroll, result).into_any_element());
        }
        div()
            .track_focus(&self.focus)
            .on_action(cx.listener(|part, _: &RunCraftPlan, _, cx| part.run(cx)))
            .on_action(cx.listener(|part, _: &StopCraftPlan, _, cx| part.stop(cx)))
            .on_action(cx.listener(|part, _: &AddCraftPlanStep, window, cx| {
                part.pick_method(None, window, cx);
            }))
            .on_action(cx.listener(|part, _: &SaveCraftPlan, window, cx| part.save(window, cx)))
            .on_action(cx.listener(|part, _: &NewCraftPlan, _, cx| part.start_new(cx)))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(self.width.probe(cx))
            .child(self.render_run(!columns, cx).flex_none())
            .child(div().flex_1().min_h_0().flex().gap(px(GAP)).children(views))
    }
}
