//! The part "Calculator": the user says which modifiers the item needs, and the page compares the
//! chance, the average attempts, and the average cost of each method.

mod goal;
mod goal_view;
mod results;

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AppContext, Context, Entity, IntoElement, ParentElement, Render, ScrollHandle, Styled,
    Subscription, Task, UniformListScrollHandle, Window, div, px,
};
use pob_build::{CancelToken, WorkProgress};
use pob_core::Game;
use pob_session::crafting::calculator::{
    CalculatorQuery, MethodOdds, TargetGroup, calculate, combined_methods,
};
use rubigo::{NumberField, NumberFieldEvent};

use self::goal::Goal;
use super::GAP;
use super::parts::CraftPart;
use super::shared::width::MeasuredWidth;
use super::state::CraftState;
use crate::session::CancelableTask;

/// Width of the part from which the goal is beside the results.
const COLUMNS_FROM: f32 = 740.;
/// Width of the goal beside the results.
const GOAL_WIDTH: f32 = 300.;
/// Width of the part for the first frame.
const FIRST_WIDTH: f32 = 640.;
/// How often a running calculation shows its progress again.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

/// A running calculation. A drop cancels it.
struct Running {
    progress: WorkProgress,
    _redraw: Task<()>,
    _work: CancelableTask,
}

/// The rows of the last calculation, and what they are for.
struct Outcome {
    query: Query,
    rows: Rc<[MethodOdds]>,
}

/// What a calculation depends on.
#[derive(Clone, PartialEq)]
struct Query {
    game: Game,
    /// Whether it has the methods that combine several items.
    combined: bool,
    calculator: CalculatorQuery,
}

/// The view of the part.
pub(super) struct Calculator {
    state: Entity<CraftState>,
    /// The game of the calculation, its rows, and its error.
    game: Game,
    goals: BTreeMap<Game, Goal>,
    /// Every modifier that a method can put on the item, or `None` while they load.
    groups: Option<Arc<[TargetGroup]>>,
    /// How many of the wanted modifiers the item needs.
    needed: Entity<NumberField>,
    combined: bool,
    running: Option<Running>,
    outcome: Option<Outcome>,
    /// Whether the item, the goal, or the prices are not those of the outcome.
    outdated: bool,
    error: Option<String>,
    width: MeasuredWidth,
    goal_scroll: ScrollHandle,
    rows_scroll: UniformListScrollHandle,
    _subscriptions: [Subscription; 2],
}

impl CraftPart for Calculator {
    fn new(state: Entity<CraftState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let needed = cx.new(|cx| {
            NumberField::new(None, window, cx)
                .integer()
                .step_buttons()
                .compact(cx)
                .aria_label("Number of wanted modifiers that the item needs", cx)
        });
        let subscriptions = [
            cx.observe(&state, |part: &mut Self, _, cx| part.sync(cx)),
            cx.subscribe(&needed, |part, _, event, cx| {
                if let NumberFieldEvent::Commit(Some(value)) = *event {
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "The field holds whole numbers from 1 to the number of modifiers."
                    )]
                    let needed = value as usize;
                    part.change_goal(|goal| goal.set_needed(needed), cx);
                }
            }),
        ];
        let mut part = Self {
            game: state.read(cx).game(),
            state,
            goals: BTreeMap::new(),
            groups: None,
            needed,
            combined: false,
            running: None,
            outcome: None,
            outdated: false,
            error: None,
            width: MeasuredWidth::default(),
            goal_scroll: ScrollHandle::new(),
            rows_scroll: UniformListScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        part.sync(cx);
        part
    }
}

impl Calculator {
    /// Reads the modifiers of the item, and compares the item and the goal with the outcome.
    fn sync(&mut self, cx: &mut Context<Self>) {
        self.groups = self.state.update(cx, CraftState::target_groups);
        let goal = self.goal(cx);
        let (needed, wanted) = (goal.needed(), goal.mods(goal::Side::Wanted).len());
        #[expect(
            clippy::cast_precision_loss,
            reason = "An item has a few wanted modifiers."
        )]
        self.needed.update(cx, |field, cx| {
            field.set_range(1., wanted.max(1) as f64);
            field.set_value(Some(needed as f64), cx);
        });
        let game = self.state.read(cx).game();
        if self.game != game {
            self.game = game;
            self.outcome = None;
            self.running = None;
            self.error = None;
        }
        // The modifiers of a changed item load first.
        if self.groups.is_some() {
            let query = self.query(cx);
            let outcome = self.outcome.as_ref();
            self.outdated = outcome.is_some_and(|outcome| Some(&outcome.query) != query.as_ref());
        }
        cx.notify();
    }

    fn goal(&self, cx: &gpui::App) -> Goal {
        let game = self.state.read(cx).game();
        self.goals.get(&game).cloned().unwrap_or_default()
    }

    fn change_goal(&mut self, change: impl FnOnce(&mut Goal), cx: &mut Context<Self>) {
        let game = self.state.read(cx).game();
        change(self.goals.entry(game).or_default());
        self.sync(cx);
    }

    /// What a calculation of the item and the goal depends on, without the combined methods.
    /// `None` without a goal, and while the modifiers load.
    fn query(&self, cx: &gpui::App) -> Option<Query> {
        let goal = self.goal(cx);
        let state = self.state.read(cx);
        let bench = state.bench().filter(|_| !goal.is_empty())?;
        Some(Query {
            game: state.game(),
            combined: self.combined,
            calculator: CalculatorQuery {
                item: bench.item().clone(),
                target: goal.target(self.groups.as_deref()?),
                extra: Vec::new(),
                assumptions: bench.assumptions().clone(),
                prices: state.prices(),
            },
        })
    }

    /// Calculates in the background. It cancels the running calculation.
    fn calculate(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let game = state.workbench().map(|workbench| &workbench.game);
        let (Some(game), Some(query)) = (game.cloned(), self.query(cx)) else {
            return;
        };
        let cancel = CancelToken::new();
        let progress = WorkProgress::new();
        let (token, shown) = (cancel.clone(), progress.clone());
        let mut calculator = query.calculator.clone();
        let work = state.session().read(cx).query(
            move |_| {
                if query.combined {
                    calculator.extra = combined_methods(&game, &calculator.item);
                }
                Ok((calculate(&game, &calculator, &token, &progress), query))
            },
            cx,
        );
        let work = cx.spawn(async move |part, cx| {
            let result = work.await;
            let _ = part.update(cx, |part, cx| part.finish(result, cx));
        });
        self.error = None;
        self.running = Some(Running {
            progress: shown,
            _redraw: cx.spawn(async move |part, cx| {
                while part.update(cx, |_, cx| cx.notify()).is_ok() {
                    cx.background_executor().timer(PROGRESS_INTERVAL).await;
                }
            }),
            _work: CancelableTask::new(cancel, work),
        });
        cx.notify();
    }

    fn finish(
        &mut self,
        result: Result<(Option<Vec<MethodOdds>>, Query), pob_session::SessionError>,
        cx: &mut Context<Self>,
    ) {
        self.running = None;
        match result {
            Ok((Some(rows), query)) => {
                self.outcome = Some(Outcome {
                    query,
                    rows: rows.into(),
                });
                self.rows_scroll
                    .scroll_to_item(0, gpui::ScrollStrategy::Top);
            }
            Ok((None, _)) => {}
            Err(error) => self.error = Some(error.to_string()),
        }
        self.sync(cx);
    }

    /// Stops the calculation. The rows of the last one stay.
    fn cancel(&mut self, cx: &mut Context<Self>) {
        self.running = None;
        cx.notify();
    }
}

impl Render for Calculator {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let columns = self.width.get(FIRST_WIDTH) >= COLUMNS_FROM;
        let goal = self.render_goal(!columns, cx);
        let results = self.render_results(cx);
        let layout = div().relative().size_full().flex().gap(px(GAP));
        let layout = if columns {
            layout.child(goal.flex_none().h_full().w(px(GOAL_WIDTH)))
        } else {
            let goal = goal.flex_none().w_full().max_h(gpui::relative(0.55));
            layout.flex_col().child(goal)
        };
        layout
            .child(results.flex_1().min_h_0().min_w_0())
            .child(self.width.probe(cx))
    }
}
