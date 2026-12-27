//! The realm, league, and listing status drop-downs that every trade dialog has. They keep the
//! choices of the app in [`TradeSite`], so the next dialog starts with them.

use gpui::{
    App, AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render, Styled,
    Subscription, Window, div, prelude::*, px,
};
use pob_build::trade::TradeStatus;
use pob_core::Game;
use pob_trade::Realm;
use rubigo::{Select, SelectEntry, SelectEvent, Theme};

use super::site::TradeSite;

/// The widest a drop-down of the controls grows.
const SELECT_MAX_WIDTH: f32 = 240.;

/// The user chose another realm, league, or status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SiteChanged;

/// The realm, league, and listing status of a trade dialog.
pub(crate) struct SiteControls {
    game: Game,
    realm: Entity<Select>,
    league: Entity<Select>,
    status: Entity<Select>,
    leagues: Vec<String>,
    loading: bool,
    error: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SiteChanged> for SiteControls {}

fn select(
    id: &'static str,
    label: &'static str,
    entries: Vec<SelectEntry>,
    cx: &mut App,
) -> Entity<Select> {
    cx.new(|cx| {
        Select::new(id, entries, cx)
            .aria_label(label)
            .fit_widest_option(px(SELECT_MAX_WIDTH))
    })
}

impl SiteControls {
    /// The controls of a dialog for `game`. A failed fetch of the leagues starts again.
    pub(crate) fn new(game: Game, cx: &mut Context<Self>) -> Self {
        TradeSite::refresh_leagues(TradeSite::realm(game, cx), cx);
        let realms = Realm::of_game(game);
        let realm_index = realms
            .iter()
            .position(|realm| *realm == TradeSite::realm(game, cx));
        let realm = select(
            "trade-realm",
            "Realm",
            realms
                .iter()
                .map(|realm| SelectEntry::option(realm.label()))
                .collect(),
            cx,
        );
        realm.update(cx, |select, cx| select.set_selected(realm_index, cx));
        let status_index = TradeStatus::ALL
            .iter()
            .position(|status| *status == TradeSite::status(cx));
        let status = select(
            "trade-status",
            "Listed",
            TradeStatus::ALL
                .iter()
                .map(|status| SelectEntry::option(status.label()))
                .collect(),
            cx,
        );
        status.update(cx, |select, cx| select.set_selected(status_index, cx));
        let league = select("trade-league", "League", Vec::new(), cx);
        let subscriptions = vec![
            cx.subscribe(&realm, move |this, _, event: &SelectEvent, cx| {
                if let SelectEvent::Change(index) = event
                    && let Some(realm) = Realm::of_game(this.game).get(*index)
                {
                    TradeSite::set_realm(*realm, cx);
                    this.sync(cx);
                    cx.emit(SiteChanged);
                }
            }),
            cx.subscribe(&league, |this, _, event: &SelectEvent, cx| {
                if let SelectEvent::Change(index) = event
                    && let Some(league) = this.leagues.get(*index).cloned()
                {
                    TradeSite::set_league(this.realm(cx), league, cx);
                    cx.emit(SiteChanged);
                }
            }),
            cx.subscribe(&status, |_, _, event: &SelectEvent, cx| {
                if let SelectEvent::Change(index) = event
                    && let Some(status) = TradeStatus::ALL.get(*index)
                {
                    TradeSite::set_status(*status, cx);
                    cx.emit(SiteChanged);
                }
            }),
            cx.observe_global::<TradeSite>(Self::sync),
        ];
        let mut controls = Self {
            game,
            realm,
            league,
            status,
            leagues: Vec::new(),
            loading: false,
            error: None,
            _subscriptions: subscriptions,
        };
        controls.sync(cx);
        controls
    }

    /// The chosen realm.
    pub(crate) fn realm(&self, cx: &App) -> Realm {
        TradeSite::realm(self.game, cx)
    }

    /// The chosen league of the controls `site`.
    pub(crate) fn league_of(site: &Entity<Self>, cx: &mut App) -> String {
        let realm = site.read(cx).realm(cx);
        TradeSite::league(realm, cx)
    }

    /// The chosen listing status.
    pub(crate) fn status(cx: &App) -> TradeStatus {
        TradeSite::status(cx)
    }

    /// Why the league list did not load, if it did not.
    pub(crate) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Shows the leagues of the chosen realm.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let realm = self.realm(cx);
        let choices = TradeSite::leagues(realm, cx);
        let chosen = TradeSite::league(realm, cx);
        let changed = choices.leagues != self.leagues;
        self.loading = choices.loading;
        self.error = choices.error;
        if changed {
            self.leagues = choices.leagues;
            let entries = self.leagues.iter().map(SelectEntry::option).collect();
            let index = self.leagues.iter().position(|league| *league == chosen);
            self.league.update(cx, |select, cx| {
                select.set_entries(entries, cx);
                select.set_selected(index, cx);
            });
            cx.emit(SiteChanged);
        }
        cx.notify();
    }
}

impl Render for SiteControls {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let label = |text: &'static str| {
            div()
                .text_size(theme.text.compact)
                .text_color(theme.colors.text_muted)
                .child(text)
        };
        let poe1 = self.game == Game::Poe1;
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .when(poe1, |row| {
                row.child(label("Realm:")).child(self.realm.clone())
            })
            .child(label("League:"))
            .child(self.league.clone())
            .when(self.loading, |row| row.child(label("Loading leagues…")))
            .child(label("Listed:"))
            .child(self.status.clone())
    }
}
