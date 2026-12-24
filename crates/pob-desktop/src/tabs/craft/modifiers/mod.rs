//! The part "Modifiers": what the item can get next, by side, with the weight and the chance of
//! each modifier and of each of its tiers. The user can add a tier to the item from the list.

mod controls;
mod group;
mod method_dialog;
mod pool;
mod tier;

use std::collections::HashSet;
use std::rc::Rc;

use gpui::{
    AnyElement, AppContext, Context, Div, Entity, IntoElement, ParentElement, Render, ScrollHandle,
    Styled, Subscription, Task, Window, div, prelude::*, px,
};
use pob_craft::pool::Slot;
use pob_session::crafting::LatestQuery;
use rubigo::{TextInput, TextInputEvent};

use self::method_dialog::MethodDialog;
use self::pool::{Outcome, Pool, Source, Subject};
use super::GAP;
use super::header::warning;
use super::methods::{Craft, MethodList, UseMethod};
use super::parts::CraftPart;
use super::shared::width::MeasuredWidth;
use super::state::CraftState;
use crate::widgets::form::muted;

/// What the part shows while a calculation runs.
const CALCULATING: &str = "Calculating the chances…";
/// Width of the part from which the sides are beside each other.
const COLUMNS_FROM: f32 = 560.;
/// Width of the part for the first frame.
const FIRST_WIDTH: f32 = 640.;

/// A modifier in the list: its side and its text.
type GroupKey = (Option<Slot>, String);

/// The view of the part.
pub(super) struct Modifiers {
    state: Entity<CraftState>,
    /// The method list of the dialog, from the first time that it opens.
    methods: Option<(Entity<MethodList>, Subscription)>,
    source: Source,
    /// What [`Self::outcome`] is for, or will be for when [`Self::task`] ends.
    subject: Option<Subject>,
    outcome: Option<Rc<Outcome>>,
    latest: LatestQuery,
    /// The running calculation.
    task: Option<Task<()>>,
    /// The modifiers that show their tiers.
    open: HashSet<GroupKey>,
    search: Entity<TextInput>,
    /// The scroll positions of the prefixes, the suffixes, and the implicit modifiers.
    scrolls: [ScrollHandle; 3],
    width: MeasuredWidth,
    _subscriptions: [Subscription; 2],
}

impl CraftPart for Modifiers {
    fn new(state: Entity<CraftState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| {
            TextInput::search(window, cx)
                .placeholder("Search the modifiers")
                .aria_label("Search the modifiers")
        });
        let subscriptions = [
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.subscribe(&search, |_, search, event, cx| {
                if *event == TextInputEvent::Cancel {
                    search.update(cx, |search, cx| search.set_text("", cx));
                }
                cx.notify();
            }),
        ];
        Self {
            state,
            methods: None,
            source: Source::AnyRoll,
            subject: None,
            outcome: None,
            latest: LatestQuery::default(),
            task: None,
            open: HashSet::new(),
            search,
            scrolls: std::array::from_fn(|_| ScrollHandle::new()),
            width: MeasuredWidth::default(),
            _subscriptions: subscriptions,
        }
    }
}

impl Modifiers {
    /// Starts the calculation when the item, the assumptions, or the source changed. The old list
    /// shows until the new one is there, but not when it is for another source.
    fn follow(&mut self, cx: &Context<Self>) {
        let state = self.state.read(cx);
        let Some(bench) = state.bench() else {
            return;
        };
        let game = state.game();
        if self.subject.as_ref().is_some_and(|old| old.game != game) {
            self.source = Source::AnyRoll;
            self.outcome = None;
            self.open.clear();
        }
        let subject = Subject {
            game,
            item: bench.item().clone(),
            assumptions: bench.assumptions().clone(),
            source: self.source.clone(),
        };
        if self.subject.as_ref() == Some(&subject) {
            return;
        }
        let (bench, source) = (bench.clone(), self.source.clone());
        let cancel = self.latest.start();
        let request = state
            .session()
            .read(cx)
            .query(move |_| Ok(Outcome::read(&bench, &source, &cancel)), cx);
        self.subject = Some(subject);
        self.task = Some(cx.spawn(async move |part, cx| {
            let outcome = request.await.ok().flatten();
            let _ = part.update(cx, |part, cx| {
                part.outcome = outcome.map(Rc::new);
                part.task = None;
                cx.notify();
            });
        }));
    }

    fn show_source(&mut self, source: Source, cx: &mut Context<Self>) {
        if self.source != source {
            self.source = source;
            self.outcome = None;
        }
        cx.notify();
    }

    /// Asks for the method. The list keeps its fossils and omens for the next time.
    fn choose_method(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.clone();
        let (methods, _) = self.methods.get_or_insert_with(|| {
            let methods = cx.new(|cx| MethodList::new(state.clone(), window, cx));
            let picked = cx.subscribe(&methods, |part, _, event: &UseMethod, cx| {
                part.pick(&event.0, cx);
            });
            (methods, picked)
        });
        let dialog = MethodDialog {
            methods: methods.clone(),
            state: state.downgrade(),
        };
        let dialog = cx.new(|_| dialog);
        state.update(cx, |state, cx| state.open_dialog(dialog, cx));
    }

    fn pick(&mut self, craft: &Craft, cx: &mut Context<Self>) {
        let source = match craft {
            Craft::Method(method) => {
                let workbench = self.state.read(cx).workbench();
                let name = workbench.and_then(|workbench| workbench.game.method_name(method));
                Source::Method {
                    method: method.clone(),
                    name: name.unwrap_or_else(|| "this method".to_owned()),
                }
            }
            Craft::NewValues => Source::NewValues,
        };
        self.state.update(cx, CraftState::close_dialog);
        self.show_source(source, cx);
    }

    /// Whether the list is of an earlier item, because the calculation for the item still runs.
    const fn is_stale(&self) -> bool {
        self.task.is_some()
    }

    fn pool(&self) -> Option<&Pool> {
        match self.outcome.as_deref()? {
            Outcome::Pool(pool) => Some(pool),
            Outcome::Notice(_) => None,
        }
    }

    fn render_outcome(&self, cx: &Context<Self>) -> AnyElement {
        match self.outcome.as_deref() {
            None if self.is_stale() => muted(CALCULATING, cx).into_any_element(),
            None => muted("The calculation did not work.", cx).into_any_element(),
            Some(Outcome::Notice(text)) => {
                warning("craft-pool-notice", text.clone().into(), cx).into_any_element()
            }
            Some(Outcome::Pool(pool)) => self.render_sides(pool, cx).into_any_element(),
        }
    }

    /// The sides beside each other, or below each other in a narrow part. Implicit modifiers have
    /// their own column, and the other sides are then below each other.
    fn render_sides(&self, pool: &Pool, cx: &Context<Self>) -> Div {
        const SIDES: [Option<Slot>; 2] = [Some(Slot::Prefix), Some(Slot::Suffix)];
        let has = |side: Option<Slot>| pool.groups.iter().any(|group| group.slot == side);
        let columns: Vec<Vec<Option<Slot>>> = if has(None) {
            let others: Vec<_> = SIDES.into_iter().filter(|&side| has(side)).collect();
            [vec![None], others]
                .into_iter()
                .filter(|column| !column.is_empty())
                .collect()
        } else {
            SIDES.map(|side| vec![side]).into()
        };
        let beside = self.width.get(FIRST_WIDTH) >= COLUMNS_FROM;
        div()
            .size_full()
            .flex()
            .gap(px(GAP))
            .when(!beside, Styled::flex_col)
            .children(columns.into_iter().map(|sides| {
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .children(
                        sides
                            .into_iter()
                            .map(|side| self.render_side(side, pool, cx).flex_1().min_h_0()),
                    )
            }))
    }
}

impl Render for Modifiers {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow(cx);
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(self.width.probe(cx))
            .child(self.render_controls(cx).flex_none())
            .child(div().flex_1().min_h_0().child(self.render_outcome(cx)))
    }
}
