//! The state that every part of the Crafting page shares: the loaded engine of each game, the item
//! on the bench, what the user saved, the open dialog, and the last error.
//!
//! A part keeps its entity, observes it, and reads [`CraftState::bench`]. It changes the item with
//! [`CraftState::change`]. Each change adds one to [`CraftState::revision`].

mod confirm;
mod load;
mod saved;
mod targets;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{AnyView, Context, Entity, EventEmitter, SharedString, Subscription, Task};
use pob_build::BaseItemOption;
use pob_core::Game;
use pob_craft::method::Method;
use pob_session::crafting::CraftingGame;
use pob_session::crafting::bench::{BenchError, CraftingBench};
use pob_session::crafting::prices::PriceTable;
use pob_session::crafting::saved::SavedCrafting;

use self::saved::SaveQueue;
use self::targets::Targets;
use super::shared::art::ItemArt;
use crate::session::{EditOutcome, SessionController};

/// The item level of a new item.
const START_ITEM_LEVEL: u16 = 86;

/// The crafting data of one game, and the item of the user in it.
pub(super) struct Workbench {
    /// The engine with its names.
    pub(super) game: Arc<CraftingGame>,
    /// The bases that a player can craft, with their positions in the game data.
    pub(super) bases: Arc<[(u32, BaseItemOption)]>,
    /// What the user settings keep.
    pub(super) saved: SavedCrafting,
    /// The leagues that the trade site had when the user last got the prices.
    pub(super) leagues: Vec<String>,
    bench: Option<CraftingBench>,
}

enum Load {
    Idle,
    Loading(
        Game,
        #[expect(dead_code, reason = "A drop stops the load.")] Task<()>,
    ),
    Failed(Game, SharedString),
}

/// What the page can show for the game of the build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Status {
    /// The crafting data is not there yet.
    Loading,
    /// The crafting data cannot be read.
    Failed(SharedString),
    /// The game has its data, but the user has not chosen an item.
    NoItem,
    /// There is an item.
    Item,
}

/// Show this method in Step by step, with its fossils and omens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ShowMethod(pub(super) Method);

impl EventEmitter<ShowMethod> for CraftState {}

/// The shared state of the Crafting page of one window.
pub(super) struct CraftState {
    session: Entity<SessionController>,
    game: Game,
    /// Whether the user opened the page. The data loads only then.
    opened: bool,
    load: Load,
    workbenches: BTreeMap<Game, Workbench>,
    /// The build item that goes to the bench when the data is there.
    wanted_item: Option<u32>,
    /// Whether the base picker opens when the data is there.
    wants_base: bool,
    /// Reads the item that the user takes from the build.
    taking: Option<Task<()>>,
    targets: Targets,
    saves: SaveQueue,
    dialog: Option<AnyView>,
    error: Option<SharedString>,
    revision: u64,
    _session: Subscription,
}

/// A seed for random results, which differs each time.
fn new_seed() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |time| {
        time.as_secs()
            .wrapping_mul(1_000_000_000)
            .wrapping_add(u64::from(time.subsec_nanos()))
    })
}

impl CraftState {
    pub(super) fn new(session: Entity<SessionController>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&session, |state, _, cx| state.follow_session(cx));
        Self {
            game: session.read(cx).active_game(),
            session,
            opened: false,
            load: Load::Idle,
            workbenches: BTreeMap::new(),
            wanted_item: None,
            wants_base: false,
            taking: None,
            targets: Targets::default(),
            saves: SaveQueue::default(),
            dialog: None,
            error: None,
            revision: 0,
            _session: subscription,
        }
    }

    /// Sets whether the base picker opens when the data of the game is there. A game whose data
    /// failed to load never opens it.
    pub(super) fn set_wants_base(&mut self, wanted: bool) {
        self.wants_base = wanted && !matches!(self.load, Load::Failed(..));
    }

    /// Whether the base picker must open now. It answers yes one time.
    pub(super) fn take_wants_base(&mut self) -> bool {
        self.workbench().is_some() && std::mem::take(&mut self.wants_base)
    }

    /// Draws the art of the items of the game.
    pub(super) fn art(&self) -> ItemArt {
        ItemArt {
            session: self.session.clone(),
            game: self.game,
        }
    }

    /// Moves in the history of the item.
    pub(super) fn move_history(
        &mut self,
        change: impl FnOnce(&mut CraftingBench),
        cx: &mut Context<Self>,
    ) {
        self.change(
            |bench| {
                change(bench);
                Ok(())
            },
            cx,
        );
    }

    /// The session of the window.
    pub(super) const fn session(&self) -> &Entity<SessionController> {
        &self.session
    }

    /// The game of the page, which is the game of the build.
    pub(super) const fn game(&self) -> Game {
        self.game
    }

    /// A number that changes with each change of the item, the game, or the saved state.
    pub(super) const fn revision(&self) -> u64 {
        self.revision
    }

    /// The crafting data of the game, or `None` until it is loaded.
    pub(super) fn workbench(&self) -> Option<&Workbench> {
        self.workbenches.get(&self.game)
    }

    /// The item, or `None` before the user chooses one.
    pub(super) fn bench(&self) -> Option<&CraftingBench> {
        self.workbench()?.bench.as_ref()
    }

    /// The prices of the league that the user chose.
    pub(super) fn prices(&self) -> PriceTable {
        let saved = self.workbench().map(|workbench| &workbench.saved);
        saved
            .and_then(|saved| saved.prices.get(saved.league.as_ref()?))
            .cloned()
            .unwrap_or_default()
    }

    /// What the page can show.
    pub(super) fn status(&self) -> Status {
        match (&self.load, self.workbench()) {
            (_, Some(workbench)) if workbench.bench.is_some() => Status::Item,
            (_, Some(_)) => Status::NoItem,
            (Load::Failed(game, error), None) if *game == self.game => {
                Status::Failed(error.clone())
            }
            _ => Status::Loading,
        }
    }

    /// Why the last action did not work.
    pub(super) const fn error(&self) -> Option<&SharedString> {
        self.error.as_ref()
    }

    /// Changes the item. An error shows in the item header until the next change. Returns whether
    /// it worked.
    pub(super) fn change(
        &mut self,
        change: impl FnOnce(&mut CraftingBench) -> Result<(), BenchError>,
        cx: &mut Context<Self>,
    ) -> bool {
        let workbench = self.workbenches.get_mut(&self.game);
        let Some(bench) = workbench.and_then(|workbench| workbench.bench.as_mut()) else {
            return false;
        };
        let result = change(bench);
        let worked = result.is_ok();
        self.error = result.err().map(|error| error.to_string().into());
        self.changed(cx);
        worked
    }

    /// Starts with a normal item of the base at `base` of the game data. The first item has the
    /// item level [`START_ITEM_LEVEL`], and a later one keeps the item level.
    pub(super) fn choose_base(&mut self, base: u32, cx: &mut Context<Self>) {
        if self.bench().is_some() {
            self.change(|bench| bench.set_base(base), cx);
            return;
        }
        let Some(workbench) = self.workbench() else {
            return;
        };
        let game = Arc::clone(&workbench.game);
        let bench = CraftingBench::from_base(game, base, START_ITEM_LEVEL, new_seed());
        self.put(bench.map_err(|error| error.to_string()), cx);
    }

    /// Puts a copy of the item `id` of the build on the bench. Its history starts empty. When
    /// the item on the bench has a history, it asks before it drops it.
    pub(super) fn take_build_item(&mut self, id: u32, cx: &mut Context<Self>) {
        let Some(workbench) = self.workbench() else {
            self.wanted_item = Some(id);
            return;
        };
        let game = Arc::clone(&workbench.game);
        let request = self.session.read(cx).query(
            move |session| session.craft_build_item(&game, id, new_seed()),
            cx,
        );
        let game = self.game;
        self.taking = Some(cx.spawn(async move |state, cx| {
            let bench = request.await.map_err(|error| error.to_string());
            let _ = state.update(cx, |state, cx| {
                if state.game == game {
                    state.offer(bench, cx);
                }
            });
        }));
    }

    fn put(&mut self, bench: Result<CraftingBench, String>, cx: &mut Context<Self>) {
        let workbench = self.workbenches.get_mut(&self.game);
        match (bench, workbench) {
            (Ok(mut bench), Some(workbench)) => {
                if let Some(assumptions) = &workbench.saved.assumptions {
                    bench.set_assumptions(assumptions.clone());
                }
                workbench.bench = Some(bench);
                self.error = None;
            }
            (Err(error), _) => self.error = Some(error.into()),
            (Ok(_), None) => {}
        }
        self.changed(cx);
    }

    /// Adds the item to the build, or with `replace` puts it in place of the build item that it
    /// came from. It is one undo step of the build.
    pub(super) fn send_to_build(&mut self, replace: bool, cx: &mut Context<Self>) {
        let Some(bench) = self.bench().cloned() else {
            return;
        };
        let state = cx.weak_entity();
        self.session.update(cx, |session, cx| {
            session.run_edit_then(
                move |session| {
                    if replace {
                        session.replace_crafted_item(&bench)
                    } else {
                        session.add_crafted_item(&bench)
                    }
                },
                move |outcome, session, cx| {
                    let error = match outcome {
                        EditOutcome::Applied => {
                            let notice = if replace {
                                "Replaced the item in the build."
                            } else {
                                "Added the item to the build."
                            };
                            session.set_notice(notice, cx);
                            None
                        }
                        EditOutcome::Failed(error) => Some(error.into()),
                        EditOutcome::Dropped => Some("Another build is open now.".into()),
                    };
                    let _ = state.update(cx, |state, cx| {
                        state.error = error;
                        cx.notify();
                    });
                },
                cx,
            );
        });
    }

    /// Shows `dialog` over the window until [`CraftState::close_dialog`].
    pub(super) fn open_dialog(&mut self, dialog: impl Into<AnyView>, cx: &mut Context<Self>) {
        self.dialog = Some(dialog.into());
        cx.notify();
    }

    /// Closes the open dialog.
    pub(super) fn close_dialog(&mut self, cx: &mut Context<Self>) {
        self.dialog = None;
        cx.notify();
    }

    /// The open dialog.
    pub(super) const fn dialog(&self) -> Option<&AnyView> {
        self.dialog.as_ref()
    }

    /// Keeps the leagues of the trade site for the next price dialog.
    pub(super) fn set_leagues(&mut self, leagues: Vec<String>) {
        if let Some(workbench) = self.workbenches.get_mut(&self.game) {
            workbench.leagues = leagues;
        }
    }

    /// Shows `error` in the item header until the next change.
    pub(super) fn show_error(&mut self, error: String, cx: &mut Context<Self>) {
        self.error = Some(error.into());
        cx.notify();
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.revision += 1;
        cx.notify();
    }
}
