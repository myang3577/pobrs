//! What the user settings keep of the Crafting page: the prices of each league, the assumptions,
//! and the plans. A change shows at once and goes to the settings file in the background.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use gpui::{App, Context, Task};
use pob_core::Game;
use pob_craft::method::Assumptions;
use pob_session::crafting::prices::PriceTable;
use pob_session::crafting::saved::{SavedCrafting, SavedPlan};
use pob_session::{BuildSession, SessionError};
use pob_trade::FALLBACK_LEAGUES;

use super::CraftState;

type Change = (Game, Box<dyn Fn(&mut SavedCrafting) + Send>);

/// The changes that wait for the settings file. Each writer takes all of them while it holds the
/// lock, so that they reach the file in their order.
pub(super) struct SaveQueue {
    changes: Sender<Change>,
    waiting: Arc<Mutex<Receiver<Change>>>,
}

impl Default for SaveQueue {
    fn default() -> Self {
        let (changes, waiting) = channel();
        Self {
            changes,
            waiting: Arc::new(Mutex::new(waiting)),
        }
    }
}

/// Writes the changes that wait to the settings file.
fn write_waiting(
    waiting: &Mutex<Receiver<Change>>,
    session: &BuildSession,
) -> Result<(), SessionError> {
    let waiting = waiting.lock().unwrap_or_else(PoisonError::into_inner);
    waiting
        .try_iter()
        .try_for_each(|(game, change)| session.update_saved_crafting(game, change))
}

impl CraftState {
    /// The chances of the modifier counts that the user set, else the same chance for each count.
    /// `None` until the crafting data is loaded.
    pub(in crate::tabs::craft) fn assumptions(&self) -> Option<Assumptions> {
        let workbench = self.workbench()?;
        let own = workbench.saved.assumptions.clone();
        Some(own.unwrap_or_else(|| workbench.game.engine().equal_assumptions()))
    }

    /// Changes what the user settings keep for the game. `change` runs on the state of the page
    /// and on the settings file, which another window can have changed.
    pub(in crate::tabs::craft) fn change_saved(
        &mut self,
        change: impl Fn(&mut SavedCrafting) + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(workbench) = self.workbenches.get_mut(&self.game) else {
            return;
        };
        change(&mut workbench.saved);
        let assumptions = self.assumptions();
        let workbench = self.workbenches.get_mut(&self.game);
        let bench = workbench.and_then(|workbench| workbench.bench.as_mut());
        if let Some((bench, assumptions)) = bench.zip(assumptions) {
            bench.set_assumptions(assumptions);
        }
        self.save(Box::new(change), cx);
        self.changed(cx);
    }

    /// Changes the prices of the league that the page shows. Without a league, it chooses the
    /// permanent one.
    pub(in crate::tabs::craft) fn change_prices(
        &mut self,
        change: impl Fn(&mut PriceTable) + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        // Another window can have chosen another league in the settings file.
        let chosen = self
            .workbench()
            .and_then(|workbench| workbench.saved.league.clone());
        let league = chosen.unwrap_or_else(|| FALLBACK_LEAGUES[0].to_owned());
        self.change_saved(
            move |saved| {
                saved.league.get_or_insert_with(|| league.clone());
                change(saved.prices.entry(league.clone()).or_default());
            },
            cx,
        );
    }

    /// The saved plans of the game.
    pub(in crate::tabs::craft) fn plans(&self) -> &[SavedPlan] {
        self.workbench()
            .map_or(&[], |workbench| &workbench.saved.plans)
    }

    /// Whether the settings have a saved plan of the game, also one of another window.
    pub(in crate::tabs::craft) fn has_saved_plans(&self, cx: &App) -> bool {
        let session = self.session.read(cx).build_session();
        !self.plans().is_empty() || !session.saved_crafting(self.game).plans.is_empty()
    }

    /// Reads the saved plans of the game again, because another window can have changed them. The
    /// changes that wait reach the settings file first.
    pub(in crate::tabs::craft) fn read_plans(&self, cx: &Context<Self>) -> Task<()> {
        let (game, waiting) = (self.game, Arc::clone(&self.saves.waiting));
        let read = self.session.read(cx).query(
            move |session| {
                write_waiting(&waiting, session)?;
                Ok(session.saved_crafting(game).plans)
            },
            cx,
        );
        cx.spawn(async move |state, cx| {
            let plans = read.await;
            let _ = state.update(cx, |state, cx| match plans {
                Ok(plans) => {
                    if let Some(workbench) = state.workbenches.get_mut(&game) {
                        workbench.saved.plans = plans;
                    }
                }
                Err(error) => state.show_error(error.to_string(), cx),
            });
        })
    }

    fn save(&self, change: Box<dyn Fn(&mut SavedCrafting) + Send>, cx: &Context<Self>) {
        // The receiver lives as long as the queue.
        let _ = self.saves.changes.send((self.game, change));
        let waiting = Arc::clone(&self.saves.waiting);
        let write = self
            .session
            .read(cx)
            .query(move |session| write_waiting(&waiting, session), cx);
        cx.spawn(async move |state, cx| {
            if let Err(error) = write.await {
                let _ = state.update(cx, |state, cx| {
                    state.error = Some(error.to_string().into());
                    cx.notify();
                });
            }
        })
        .detach();
    }
}
