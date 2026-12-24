//! Loads the crafting data of a game when the page opens, and follows the game of the build.

use gpui::Context;
use pob_core::Game;

use super::{CraftState, Load, Workbench};

impl CraftState {
    /// Loads the data of the game when the user opens the page.
    pub(in crate::tabs::craft) fn open(&mut self, cx: &mut Context<Self>) {
        self.opened = true;
        self.follow_session(cx);
    }

    /// Shows the game of the build. A dialog of the other game closes.
    pub(super) fn follow_session(&mut self, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let game = session.active_game();
        let loaded = session.is_data_loaded(game);
        if game != self.game {
            self.game = game;
            self.wanted_item = None;
            self.wants_base = false;
            self.dialog = None;
            self.error = None;
            self.changed(cx);
        }
        if self.opened && loaded && self.workbench().is_none() && !self.has_tried(game) {
            self.load_game(game, cx);
        }
    }

    fn has_tried(&self, game: Game) -> bool {
        match &self.load {
            Load::Idle => false,
            Load::Loading(own, _) | Load::Failed(own, _) => *own == game,
        }
    }

    fn load_game(&mut self, game: Game, cx: &mut Context<Self>) {
        let request = self.session.read(cx).query(
            move |session| {
                let data = session.crafting(game)?;
                Ok(Workbench {
                    bases: data.bases().into(),
                    game: data,
                    saved: session.saved_crafting(game),
                    leagues: Vec::new(),
                    bench: None,
                })
            },
            cx,
        );
        let task = cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                match result {
                    Ok(workbench) => {
                        state.load = Load::Idle;
                        state.workbenches.insert(game, workbench);
                    }
                    Err(error) => {
                        state.load = Load::Failed(game, error.to_string().into());
                        state.wants_base = false;
                    }
                }
                state.changed(cx);
                if game == state.game
                    && let Some(item) = state.wanted_item.take()
                {
                    state.take_build_item(item, cx);
                }
            });
        });
        self.load = Load::Loading(game, task);
        cx.notify();
    }
}
