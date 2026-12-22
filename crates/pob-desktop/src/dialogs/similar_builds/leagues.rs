//! The build leagues of poe.ninja for the similar builds dialogs. The app fetches the list of
//! each game once and every dialog shares it. After a failed fetch, the next dialog fetches again.

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{App, Global};
use pob_core::Game;
use pob_session::poe_ninja::{BuildLeague, BuildLeagueSource};

/// The state of the league list of a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LeagueList {
    /// The fetch has not finished.
    Loading,
    /// The public build leagues, the current league first.
    Ready(Vec<BuildLeague>),
    /// Why the list did not load.
    Failed(String),
}

/// The league lists of the app.
pub(crate) struct PoeNinjaLeagues {
    source: Arc<dyn BuildLeagueSource>,
    lists: HashMap<Game, LeagueList>,
}

impl Global for PoeNinjaLeagues {}

impl PoeNinjaLeagues {
    /// Makes `source` the way of the app to the league lists.
    pub(crate) fn install(source: Arc<dyn BuildLeagueSource>, cx: &mut App) {
        cx.set_global(Self {
            source,
            lists: HashMap::new(),
        });
    }

    /// The league list of `game` for a dialog that opens. It starts a fetch if the list has not
    /// loaded and no fetch runs.
    pub(crate) fn open(game: Game, cx: &mut App) -> LeagueList {
        let Some(leagues) = cx.try_global::<Self>() else {
            return LeagueList::Failed("the app has no way to poe.ninja".to_owned());
        };
        match leagues.lists.get(&game) {
            Some(list @ (LeagueList::Loading | LeagueList::Ready(_))) => list.clone(),
            None | Some(LeagueList::Failed(_)) => {
                let source = leagues.source.clone();
                Self::fetch(game, source, cx)
            }
        }
    }

    /// The league list of `game`. `None` before the first fetch.
    pub(crate) fn list(game: Game, cx: &App) -> Option<LeagueList> {
        cx.try_global::<Self>()?.lists.get(&game).cloned()
    }

    fn fetch(game: Game, source: Arc<dyn BuildLeagueSource>, cx: &mut App) -> LeagueList {
        cx.global_mut::<Self>()
            .lists
            .insert(game, LeagueList::Loading);
        let fetched = cx
            .background_executor()
            .spawn(async move { source.build_leagues(game) });
        cx.spawn(async move |cx| {
            let list = match fetched.await {
                Ok(leagues) => LeagueList::Ready(leagues),
                Err(error) => LeagueList::Failed(error.to_string()),
            };
            cx.update_global::<Self, _>(|leagues, _| {
                leagues.lists.insert(game, list);
            });
        })
        .detach();
        LeagueList::Loading
    }
}
