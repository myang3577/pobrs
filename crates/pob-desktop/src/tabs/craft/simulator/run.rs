//! The run of the plan: its numbers, the Run button, the progress, and the last result.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyElement, Context, Div, Entity, IntoElement, ParentElement, SharedString, Styled, Task, div,
    prelude::*, px, relative,
};
use pob_build::WorkProgress;
use pob_session::crafting::LatestQuery;
use pob_session::crafting::simulator::{SimulatorQuery, SimulatorView, simulate};
use rubigo::{Button, IconName, NumberField, Panel, Theme};

use super::Simulator;
use crate::tabs::craft::craft_hue;
use crate::tabs::craft::header::warning;
use crate::widgets::form::{labeled, muted};

/// How often the view shows the progress again.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
/// Width of a number field.
const FIELD_WIDTH: f32 = 110.;
/// Height of the progress bar.
const BAR_HEIGHT: f32 = 6.;

/// A result and the query that it answers.
pub(super) struct Outcome {
    pub(super) query: SimulatorQuery,
    pub(super) view: SimulatorView,
    /// Whether the user stopped the run before all items were done.
    pub(super) stopped: bool,
}

struct Running {
    progress: WorkProgress,
    /// Waits for the result.
    _task: Task<()>,
    /// Shows the progress at intervals.
    _redraw: Task<()>,
}

/// The running simulation and the last result of one game.
#[derive(Default)]
pub(super) struct Runner {
    latest: LatestQuery,
    running: Option<Running>,
    outcome: Option<Rc<Outcome>>,
    error: Option<SharedString>,
}

impl Runner {
    pub(super) const fn outcome(&self) -> Option<&Rc<Outcome>> {
        self.outcome.as_ref()
    }

    pub(super) const fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// Stops the run. The items that are done give a result.
    pub(super) fn cancel(&mut self) {
        self.latest.cancel();
    }

    fn finish(&mut self, result: Result<Option<Outcome>, String>) {
        self.running = None;
        match result {
            Ok(Some(outcome)) => self.outcome = Some(Rc::new(outcome)),
            // The run stopped before the first item was done, so the last result stays.
            Ok(None) => {}
            Err(error) => self.error = Some(error.into()),
        }
    }
}

impl Simulator {
    /// Why the plan cannot run now.
    fn problem(&mut self, cx: &Context<Self>) -> Option<String> {
        let bench = self.state.read(cx).bench()?;
        let (game, item) = (Arc::clone(bench.game()), bench.item().clone());
        self.desk().draft.problem(&game, &item)
    }

    /// Plays the plan in the background.
    pub(in crate::tabs::craft) fn run(&mut self, cx: &mut Context<Self>) {
        let fields = [&self.fields.items, &self.fields.limit, &self.fields.seed];
        for field in fields.map(Entity::clone) {
            field.update(cx, NumberField::commit);
        }
        self.read_fields(cx);
        if self.desk().runner.is_running() || self.problem(cx).is_some() {
            return;
        }
        let game = self
            .state
            .read(cx)
            .bench()
            .map(|bench| Arc::clone(bench.game()));
        let (Some(query), Some(crafting)) = (self.query(cx), game) else {
            return;
        };
        let progress = WorkProgress::new();
        let (cancel, shown) = (self.desk().runner.latest.start(), progress.clone());
        let session = self.state.read(cx).session().clone();
        let request = session.read(cx).query(
            move |_| {
                Ok(
                    simulate(&crafting, &query, &cancel, &progress).map(|report| {
                        let done = report.items();
                        (done > 0).then(|| Outcome {
                            view: SimulatorView::new(&crafting, &query, &report),
                            stopped: usize::try_from(done) != Ok(query.items),
                            query,
                        })
                    }),
                )
            },
            cx,
        );
        let game = self.game;
        let task = cx.spawn(async move |part, cx| {
            let result = match request.await {
                Ok(Ok(outcome)) => Ok(outcome),
                Ok(Err(error)) => Err(error.to_string()),
                Err(error) => Err(error.to_string()),
            };
            let _ = part.update(cx, |part, cx| {
                if let Some(desk) = part.desks.get_mut(&game) {
                    desk.runner.finish(result);
                }
                part.refresh(cx);
            });
        });
        let redraw = cx.spawn(async move |part, cx| {
            loop {
                cx.background_executor().timer(PROGRESS_INTERVAL).await;
                if part.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        let runner = &mut self.desk().runner;
        runner.error = None;
        runner.running = Some(Running {
            progress: shown,
            _task: task,
            _redraw: redraw,
        });
        self.shows_result = true;
        cx.notify();
    }

    /// Stops the run of the game of the page.
    pub(in crate::tabs::craft) fn stop(&mut self, cx: &mut Context<Self>) {
        self.desk().runner.cancel();
        cx.notify();
    }

    /// The numbers and the button of the run. A narrow part also has the switch between the plan
    /// and the result here.
    pub(super) fn render_run(&mut self, switch: bool, cx: &mut Context<Self>) -> Panel {
        let problem = self.problem(cx);
        let desk = self.desk();
        let running = desk.runner.running.as_ref();
        let percent = running.map(|running| running.progress.percent());
        let error = desk.runner.error.clone();
        let field = |name: &'static str, label, field: &Entity<NumberField>| {
            let control = div().w(px(FIELD_WIDTH)).child(field.clone());
            labeled(label, control.debug_selector(|| name.to_owned()), cx)
        };
        let button = if percent.is_some() {
            Button::new("craft-sim-stop", "Cancel")
                .icon(IconName::X)
                .on_click(cx.listener(|part, _, _, cx| part.stop(cx)))
        } else {
            Button::new("craft-sim-run", "Run")
                .icon(IconName::FlaskConical)
                .primary()
                .disabled(problem.is_some())
                .on_click(cx.listener(|part, _, _, cx| part.run(cx)))
        };
        let status = match (percent, problem) {
            (Some(percent), _) => Some(render_progress(percent, cx)),
            (None, Some(problem)) => Some(
                muted(problem, cx)
                    .debug_selector(|| "craft-sim-problem".to_owned())
                    .into_any_element(),
            ),
            (None, None) => None,
        };
        let panel = Panel::new("Simulate the plan").icon(IconName::FlaskConical, craft_hue());
        let panel = if switch {
            panel.action(self.render_switch(cx))
        } else {
            panel
        };
        panel
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .gap(px(12.))
                    .child(field("craft-sim-items", "Items", &self.fields.items))
                    .child(field(
                        "craft-sim-limit",
                        "Most uses per item",
                        &self.fields.limit,
                    ))
                    .child(field("craft-sim-seed", "Seed", &self.fields.seed))
                    .child(button)
                    .children(status.map(|status| div().flex_1().min_w(px(160.)).child(status))),
            )
            .children(error.map(|error| warning("craft-sim-error", error, cx).mt(px(8.))))
    }
}

fn render_progress(percent: u8, cx: &Context<Simulator>) -> AnyElement {
    div()
        .debug_selector(|| "craft-sim-progress".to_owned())
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(muted(format!("Simulating… {percent}%"), cx))
        .child(share_bar(f32::from(percent) / 100., cx))
        .into_any_element()
}

/// A bar that is filled for `share` of its width.
pub(super) fn share_bar(share: f32, cx: &Context<Simulator>) -> Div {
    let theme = Theme::get(cx);
    div()
        .w_full()
        .h(px(BAR_HEIGHT))
        .rounded(px(BAR_HEIGHT / 2.))
        .overflow_hidden()
        .bg(theme.colors.hairline)
        .child(
            div()
                .h_full()
                .w(relative(share.clamp(0., 1.)))
                .rounded(px(BAR_HEIGHT / 2.))
                .bg(craft_hue()),
        )
}
