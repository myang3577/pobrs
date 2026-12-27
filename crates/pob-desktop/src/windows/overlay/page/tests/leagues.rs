//! Tests for the leagues of the price checks.

use std::sync::Arc;

use gpui::TestAppContext;
use pob_core::Game;
use pob_trade::{TradeAnswer, TradeError, TradeRequest, TradeTransport};
use rubigo::SelectEvent;
use serde_json::json;

use super::TestPage;

/// A trade site with one challenge league, or without an answer.
#[derive(Debug)]
pub(super) struct LeagueSite {
    pub(super) is_up: bool,
}

impl TradeTransport for LeagueSite {
    fn send(&self, request: &TradeRequest) -> Result<TradeAnswer, TradeError> {
        if !self.is_up {
            return Err(TradeError::Request("the site is down".to_owned()));
        }
        let realm = if request.url.contains("trade2") {
            "poe2"
        } else {
            "pc"
        };
        let leagues = json!({ "result": [
            { "id": "Standard", "realm": realm },
            { "id": "Keepers", "realm": realm },
        ] });
        Ok(TradeAnswer {
            status: 200,
            headers: Vec::new(),
            body: leagues.to_string(),
        })
    }
}

const ERROR: &str = "Couldn't load the leagues from the trade site.";

impl TestPage<'_> {
    fn shown_league(&self, index: usize) -> Option<String> {
        self.page.read_with(self.cx, |page, cx| {
            let select = page.leagues[index].select.read(cx);
            select.selected_label().map(str::to_owned)
        })
    }

    /// Picks `league` in the drop-down for `PoE` 1.
    fn pick(&mut self, league: &str) {
        let (select, position) = self.page.read_with(self.cx, |page, _| {
            let choice = &page.leagues[0];
            let position = choice.leagues.iter().position(|entry| entry == league);
            (choice.select.clone(), position)
        });
        let position = position.unwrap_or_else(|| unreachable!("{league} is in the list"));
        select.update(self.cx, |select, cx| {
            select.set_selected(Some(position), cx);
            cx.emit(SelectEvent::Change(position));
        });
        self.cx.run_until_parked();
    }

    fn saved_league(&self) -> Option<String> {
        self.settings().league(Game::Poe1).map(str::to_owned)
    }
}

#[gpui::test]
fn the_current_league_is_chosen_until_the_user_picks_another_one(cx: &mut TestAppContext) {
    let mut page = TestPage::open("overlay_leagues", cx);
    for index in [0, 1] {
        assert_eq!(page.shown_league(index).as_deref(), Some("Keepers"));
    }
    assert_eq!(page.saved_league(), None);
    page.pick("Standard");
    assert_eq!(page.saved_league().as_deref(), Some("Standard"));
    assert_eq!(page.settings().league(Game::Poe2), None);

    page.pick("Keepers");
    assert_eq!(
        page.saved_league(),
        None,
        "the choice follows the next league"
    );
}

#[gpui::test]
fn the_page_works_without_the_trade_site(cx: &mut TestAppContext) {
    let site = Arc::new(LeagueSite { is_up: false });
    let mut page = TestPage::open_with("overlay_leagues_down", site, |_| {}, cx);
    assert!(page.shows(ERROR));
    assert_eq!(
        page.shown_league(0),
        None,
        "the page does not know the league"
    );
    page.change_elsewhere(|settings| settings.set_league(Game::Poe1, Some("Keepers".to_owned())));
    assert_eq!(page.shown_league(0).as_deref(), Some("Keepers"));
    page.pick("Standard");
    assert_eq!(page.saved_league().as_deref(), Some("Standard"));
}
