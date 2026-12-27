//! The leagues of the price checks. The settings have no league while the user follows the current
//! one, which is the first league of the trade site.

use gpui::{App, AppContext, Context, Entity, Subscription, Window};
use pob_core::Game;
use pob_trade::Realm;
use rubigo::{Select, SelectEntry, SelectEvent};

use super::OverlayPage;
use crate::dialogs::trade::site::TradeSite;

/// The drop-down for the league of a game.
pub(super) struct LeagueChoice {
    pub(super) game: Game,
    pub(super) select: Entity<Select>,
    pub(super) leagues: Vec<String>,
    /// Whether the first league is the current league of the game.
    knows_current: bool,
    /// Why the list did not load.
    pub(super) error: Option<String>,
    _changes: Subscription,
}

impl LeagueChoice {
    pub(super) fn new(game: Game, window: &mut Window, cx: &mut Context<OverlayPage>) -> Self {
        let (id, label) = match game {
            Game::Poe1 => ("overlay-league-poe1", "PoE 1 league"),
            Game::Poe2 => ("overlay-league-poe2", "PoE 2 league"),
        };
        let select = cx.new(|cx| {
            Select::new(id, Vec::new(), cx)
                .aria_label(label)
                .placeholder("Current league")
        });
        let changes = cx.subscribe_in(
            &select,
            window,
            move |page, _, event: &SelectEvent, window, cx| {
                if let SelectEvent::Change(index) = event {
                    page.pick_league(game, *index, window, cx);
                }
            },
        );
        Self {
            game,
            select,
            leagues: Vec::new(),
            knows_current: false,
            error: None,
            _changes: changes,
        }
    }

    const fn realm(&self) -> Realm {
        Realm::of_game(self.game)[0]
    }

    /// Loads the list again if it failed or is old.
    pub(super) fn retry(&self, cx: &mut App) {
        TradeSite::refresh_leagues(self.realm(), cx);
    }

    /// Shows `chosen`, the league of the settings, in the list of the trade site.
    fn show(&mut self, chosen: Option<&str>, cx: &mut App) {
        let mut choices = TradeSite::leagues(self.realm(), cx);
        self.knows_current = !choices.loading && choices.error.is_none();
        self.error = choices.error;
        let position = |leagues: &[String]| {
            chosen.and_then(|chosen| leagues.iter().position(|league| league == chosen))
        };
        let mut selected = position(&choices.leagues);
        if selected.is_none() {
            if self.knows_current {
                selected = Some(0);
            } else if let Some(chosen) = chosen {
                choices.leagues.insert(0, chosen.to_owned());
                selected = Some(0);
            }
        }
        let changed = choices.leagues != self.leagues;
        self.select.update(cx, |select, cx| {
            if changed {
                let entries = choices.leagues.iter().map(SelectEntry::option).collect();
                select.set_entries(entries, cx);
            }
            select.set_selected(selected, cx);
            select.set_disabled(choices.loading, cx);
        });
        self.leagues = choices.leagues;
    }
}

impl OverlayPage {
    /// Shows the lists of the trade site, and the leagues of the settings in them.
    pub(super) fn show_leagues(&mut self, cx: &mut Context<Self>) {
        for choice in &mut self.leagues {
            choice.show(self.settings.league(choice.game), cx);
        }
        cx.notify();
    }

    fn pick_league(
        &mut self,
        game: Game,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.follow(window, cx);
        let Some(choice) = self.leagues.iter().find(|choice| choice.game == game) else {
            return;
        };
        let is_current = choice.knows_current && index == 0;
        let league = choice.leagues.get(index).filter(|_| !is_current).cloned();
        let mut settings = self.settings.clone();
        settings.set_league(game, league);
        self.save(settings, cx);
        self.show_leagues(cx);
    }
}
