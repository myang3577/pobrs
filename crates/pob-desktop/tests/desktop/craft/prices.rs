//! The Prices dialog on a fake trade site: the prices of the user, the prices of the currency
//! exchange, and the assumptions.

use std::sync::{Arc, Mutex, PoisonError};

use gpui::TestAppContext;
use pob_core::Game;
use pob_session::crafting::prices::{PriceTable, PriceUnit, UserPrice};
use pob_session::crafting::saved::SavedCrafting;
use pob_trade::{TradeAnswer, TradeError, TradeRequest, TradeTransport};
use serde_json::json;

use super::{ItemsShell, build, open_ring, write_rules};
use crate::items::open_items_on;

const CHAOS: &str = "Metadata/Items/Currency/CurrencyRerollRare";
const DIVINE: &str = "Metadata/Items/Currency/CurrencyModValues";
const ALCHEMY: &str = "Metadata/Items/Currency/CurrencyUpgradeToRare";

/// A trade site with the league Keepers, where a Divine Orb costs 200 Chaos Orbs.
#[derive(Debug, Default)]
struct FakeExchange(Mutex<Vec<String>>);

impl FakeExchange {
    fn urls(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl TradeTransport for FakeExchange {
    fn send(&self, request: &TradeRequest) -> Result<TradeAnswer, TradeError> {
        let url = request.url.clone();
        let body = if url.ends_with("data/leagues") {
            json!({ "result": [
                { "id": "Standard", "realm": "pc" }, { "id": "Keepers", "realm": "pc" },
            ] })
        } else if url.ends_with("data/static") {
            json!({ "result": [{ "entries": [
                { "id": "divine", "text": "Divine Orb" }, { "id": "chaos", "text": "Chaos Orb" },
            ] }] })
        } else {
            json!({ "markets": [{
                "league": "Keepers",
                "market_pair": [CHAOS, DIVINE],
                "lowest_ratio": { CHAOS: 200, DIVINE: 1 },
                "highest_stock": { CHAOS: 500, DIVINE: 500 },
            }] })
        };
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(url);
        Ok(TradeAnswer {
            status: 200,
            headers: Vec::new(),
            body: body.to_string(),
        })
    }
}

impl ItemsShell<'_> {
    /// What the settings file has for the game.
    fn saved_crafting(&mut self, game: Game) -> SavedCrafting {
        self.cx.run_until_parked();
        self.session.read_with(self.cx, |session, _| {
            session.build_session().saved_crafting(game)
        })
    }

    /// Changes the settings file as another window does.
    fn change_in_other_window(&mut self, game: Game, change: impl FnOnce(&mut SavedCrafting)) {
        self.cx.run_until_parked();
        let written = self.session.read_with(self.cx, |session, _| {
            session.build_session().update_saved_crafting(game, change)
        });
        assert!(written.is_ok(), "write the settings");
    }

    /// The saved prices of the chosen league.
    fn saved_prices(&mut self, game: Game) -> PriceTable {
        let saved = self.saved_crafting(game);
        let league = saved.league.unwrap_or_default();
        saved.prices.get(&league).cloned().unwrap_or_default()
    }
}

/// Opens the Prices dialog for a Steel Ring of `PoE` 1 with `site` as the trade site.
fn open_exchange<'a>(
    label: &str,
    site: &Arc<FakeExchange>,
    cx: &'a mut TestAppContext,
) -> Option<ItemsShell<'a>> {
    let trade: Arc<dyn TradeTransport> = site.clone();
    let game = Game::Poe1;
    let data = |fixture: &_| {
        let dir = write_rules(fixture, game);
        let trade = json!({
            "game": game, "upstream_commit": "test", "query_mods": {}, "pseudo_stats": [],
            "currency_names": { DIVINE: "Divine Orb" },
        });
        let written = std::fs::write(dir.join("trade-poe1.json"), trade.to_string());
        assert!(written.is_ok(), "write the trade data");
        dir
    };
    let mut shell = open_items_on(label, &build(game), data, trade, cx)?;
    shell.click("rail-item-crafting");
    shell.click("craft-start-base");
    shell.keys("s t e e l enter");
    shell.click("craft-prices-open");
    Some(shell)
}

#[gpui::test]
fn the_prices_of_the_user_stay_in_the_settings(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("prices_user", Game::Poe1, cx) else {
        return;
    };
    shell.click("craft-prices-open");
    shell.keys("a l c h e m y");
    shell.click("craft-price-0");
    shell.keys("0 . 5 enter");
    let price = shell.saved_prices(Game::Poe1).user_price(ALCHEMY);
    assert_eq!(price.map(|price| price.amount), Some(0.5));
    shell.click("craft-price-reset-0");
    assert_eq!(shell.saved_prices(Game::Poe1).user_price(ALCHEMY), None);
}

#[gpui::test]
fn the_current_prices_come_only_after_a_click(cx: &mut TestAppContext) {
    let (site, game) = (Arc::new(FakeExchange::default()), Game::Poe1);
    let Some(mut shell) = open_exchange("prices_exchange", &site, cx) else {
        return;
    };
    assert_eq!(site.urls(), Vec::<String>::new());
    shell.click("craft-prices-fetch");
    assert_eq!(site.urls().len(), 3);
    let saved = shell.saved_crafting(game);
    assert_eq!(saved.league.as_deref(), Some("Keepers"));
    let price = shell.saved_prices(game).price(CHAOS);
    assert_eq!(price.map(|(amount, _)| amount), Some(0.005));
    shell.click("craft-prices-unit-chaos");
    let price = shell.saved_prices(game).price(DIVINE);
    assert_eq!(price.map(|(amount, _)| amount), Some(200.0));
}

#[gpui::test]
fn a_site_that_cannot_be_reached_shows_the_reason(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("prices_offline", Game::Poe2, cx) else {
        return;
    };
    shell.click("craft-prices-open");
    shell.click("craft-prices-fetch");
    assert!(shell.paints("craft-prices-error"));
    assert_eq!(shell.saved_crafting(Game::Poe2), SavedCrafting::default());
}

#[gpui::test]
fn the_assumptions_change_the_next_results(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("prices_assumptions", Game::Poe1, cx) else {
        return;
    };
    shell.click("craft-prices-open");
    for count in [4, 5] {
        shell.click(&format!("craft-assumption-{count}"));
        shell.keys("secondary-a 0 enter");
    }
    let counts = [(4, 0), (5, 0), (6, 1)];
    let rare =
        |shell: &mut ItemsShell<'_>| shell.bench(|bench| bench.assumptions().rare_mods.0.clone());
    assert_eq!(rare(&mut shell), counts);
    shell.click("craft-assumption-6");
    shell.keys("secondary-a 0 enter");
    assert_eq!(rare(&mut shell), counts, "one count keeps a chance");
    shell.keys("escape");
    shell.click("craft-method-Orb of Alchemy");
    assert_eq!(shell.craft_mods().len(), 6);
    let saved = shell.saved_crafting(Game::Poe1).assumptions;
    assert_eq!(saved.map(|own| own.rare_mods.0), Some(counts.to_vec()));
}

#[gpui::test]
fn a_typed_price_keeps_the_league_and_the_unit_of_its_window(cx: &mut TestAppContext) {
    let game = Game::Poe1;
    let Some(mut shell) = open_ring("prices_windows", game, cx) else {
        return;
    };
    shell.click("craft-prices-open");
    shell.keys("a l c h e m y");
    shell.click("craft-price-0");
    shell.keys("2 enter");
    shell.click("craft-prices-unit-chaos");

    shell.change_in_other_window(game, |saved| {
        saved.league = Some("Keepers".to_owned());
        saved.prices.entry("Standard".to_owned()).or_default().unit = PriceUnit::Divine;
    });
    shell.click("craft-price-0");
    shell.keys("secondary-a 5 enter");

    let saved = shell.saved_crafting(game);
    assert_eq!(saved.league.as_deref(), Some("Keepers"));
    assert!(!saved.prices.contains_key("Keepers"));
    let standard = saved.prices.get("Standard");
    let price = standard.and_then(|prices| prices.user_price(ALCHEMY));
    let typed = UserPrice {
        amount: 5.,
        unit: PriceUnit::Chaos,
    };
    assert_eq!(price, Some(typed));
}

#[gpui::test]
fn a_chance_keeps_the_chances_of_another_window(cx: &mut TestAppContext) {
    let game = Game::Poe1;
    let Some(mut shell) = open_ring("prices_chances", game, cx) else {
        return;
    };
    shell.click("craft-prices-open");
    shell.click("craft-assumption-4");
    shell.keys("secondary-a 7 enter");
    shell.change_in_other_window(game, |saved| {
        if let Some(assumptions) = &mut saved.assumptions {
            assumptions.rare_mods.0 = vec![(4, 7), (5, 3), (6, 0)];
        }
    });
    shell.click("craft-assumption-4");
    shell.keys("secondary-a 2 enter");
    let rare = |shell: &mut ItemsShell<'_>| {
        let saved = shell.saved_crafting(game).assumptions;
        saved.map(|own| own.rare_mods.0)
    };
    assert_eq!(rare(&mut shell), Some(vec![(4, 2), (5, 3), (6, 0)]));

    shell.change_in_other_window(game, |saved| saved.assumptions = None);
    shell.click("craft-assumption-5");
    shell.keys("secondary-a 9 enter");
    assert_eq!(rare(&mut shell), Some(vec![(4, 1), (5, 9), (6, 1)]));
}

#[gpui::test]
fn the_unit_does_not_choose_a_league(cx: &mut TestAppContext) {
    let (site, game) = (Arc::new(FakeExchange::default()), Game::Poe1);
    let Some(mut shell) = open_exchange("prices_unit_fetch", &site, cx) else {
        return;
    };
    shell.click("craft-prices-unit-chaos");
    assert_eq!(shell.saved_crafting(game), SavedCrafting::default());
    shell.click("craft-prices-fetch");
    let saved = shell.saved_crafting(game);
    assert_eq!(saved.league.as_deref(), Some("Keepers"));
    assert_eq!(shell.saved_prices(game).unit, PriceUnit::Chaos);
    shell.click("craft-prices-unit-divine");
    assert_eq!(shell.saved_prices(game).unit, PriceUnit::Divine);
}

#[gpui::test]
fn the_first_typed_price_has_the_unit_of_the_dialog(cx: &mut TestAppContext) {
    let game = Game::Poe1;
    let Some(mut shell) = open_ring("prices_unit_typed", game, cx) else {
        return;
    };
    shell.click("craft-prices-open");
    shell.keys("a l c h e m y");
    shell.click("craft-prices-unit-chaos");
    assert_eq!(shell.saved_crafting(game), SavedCrafting::default());
    shell.click("craft-price-0");
    shell.keys("3 enter");
    let saved = shell.saved_crafting(game);
    assert_eq!(saved.league.as_deref(), Some("Standard"));
    let prices = shell.saved_prices(game);
    assert_eq!(prices.unit, PriceUnit::Chaos);
    let typed = UserPrice {
        amount: 3.,
        unit: PriceUnit::Chaos,
    };
    assert_eq!(prices.user_price(ALCHEMY), Some(typed));
}
