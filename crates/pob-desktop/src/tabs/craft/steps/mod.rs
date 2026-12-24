//! The part "Step by step": the user picks a method, sees its random result on the item, and goes
//! back and forth in the history.

mod history;
mod reveal;

use std::rc::Rc;

use gpui::{
    AppContext, Context, Entity, IntoElement, ParentElement, Render, ScrollHandle, Styled,
    Subscription, Task, Window, div, prelude::*, px,
};
use pob_session::crafting::bench::CraftingBench;
use rubigo::{IconName, Panel};

use self::history::HistoryView;
use super::methods::{Craft, MethodList, UseMethod};
use super::parts::CraftPart;
use super::shared::estimate::estimate_chip;
use super::shared::width::MeasuredWidth;
use super::state::CraftState;
use super::{GAP, craft_hue};

/// Width of the part from which the history is beside the methods.
const COLUMNS_FROM: f32 = 740.;
/// Width of the history beside the methods.
const HISTORY_WIDTH: f32 = 290.;
/// Height of the history below the methods.
const HISTORY_HEIGHT: f32 = 270.;
/// Width of the part for the first frame.
const FIRST_WIDTH: f32 = 640.;

/// The view of the part.
pub(super) struct StepByStep {
    state: Entity<CraftState>,
    methods: Entity<MethodList>,
    /// The history of the item at `history_revision` of the state.
    history: Rc<HistoryView>,
    history_revision: Option<u64>,
    history_task: Option<Task<()>>,
    history_scroll: ScrollHandle,
    width: MeasuredWidth,
    _subscriptions: [Subscription; 3],
}

impl CraftPart for StepByStep {
    fn new(state: Entity<CraftState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let methods = cx.new(|cx| MethodList::new(state.clone(), window, cx));
        let subscriptions = [
            cx.observe(&state, |part: &mut Self, _, cx| part.read_history(cx)),
            cx.observe(&methods, |_, _, cx| cx.notify()),
            cx.subscribe(&methods, |part, _, event: &UseMethod, cx| {
                part.use_method(&event.0, cx);
            }),
        ];
        let mut part = Self {
            state,
            methods,
            history: Rc::default(),
            history_revision: None,
            history_task: None,
            history_scroll: ScrollHandle::new(),
            width: MeasuredWidth::default(),
            _subscriptions: subscriptions,
        };
        part.read_history(cx);
        part
    }
}

impl StepByStep {
    fn use_method(&self, craft: &Craft, cx: &mut Context<Self>) {
        let worked = self.state.update(cx, |state, cx| {
            state.change(
                |bench| match craft {
                    Craft::Method(method) => bench.apply(method),
                    Craft::NewValues => bench.reroll_values(),
                },
                cx,
            )
        });
        if worked && let Craft::Method(method) = craft {
            self.methods
                .update(cx, |methods, cx| methods.spend_omens(method, cx));
        }
    }
}

impl Render for StepByStep {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let choice = self.state.read(cx).bench().and_then(CraftingBench::choice);
        let main = if let Some(choice) = choice {
            Self::render_choice(&choice, cx)
        } else {
            let chip = estimate_chip("craft-steps-estimate", self.methods.read(cx).reasons());
            let panel = Panel::new("Methods").icon(IconName::Hammer, craft_hue());
            let panel = match chip {
                Some(chip) => panel.action(chip),
                None => panel,
            };
            panel.child(div().flex_1().min_h_0().child(self.methods.clone()))
        };
        let columns = self.width.get(FIRST_WIDTH) >= COLUMNS_FROM;
        let history = self.render_history(window, cx);
        div()
            .relative()
            .size_full()
            .flex()
            .gap(px(GAP))
            .when(!columns, Styled::flex_col)
            .child(self.width.probe(cx))
            .child(main.flex_1().min_h_0().min_w_0())
            .child(if columns {
                history.flex_none().h_full().w(px(HISTORY_WIDTH))
            } else {
                history.flex_none().w_full().h(px(HISTORY_HEIGHT))
            })
    }
}
