//! The trade dialogs of the Gear page on a fake trade site: "Trade for these items" finds, rates,
//! and equips a listing, and Buy Similar opens the search of an item on the trade site.

use std::sync::{Arc, Mutex, PoisonError};

use gpui::TestAppContext;
use pob_desktop::tabs::items::HoverPlace;
use pob_fixtures::{DesktopFixture, item_base};
use pob_session::views::items::database::upgrades::UpgradeSource;
use pob_trade::{TradeAnswer, TradeError, TradeRequest, TradeTransport};
use serde_json::{Value, json};

use super::upgrades::browser;
use super::{ITEMS_XML, ItemsShell, open_items_on, write_poe1_data};
use crate::support::menu::choose;

const SITE: &str = "https://www.pathofexile.com/";

/// What the searches of [`FakeSite`] find.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Found {
    /// A helmet with 90 life.
    #[default]
    Helmet,
    /// A ring, which does not fit the slot of a helmet.
    Ring,
    Nothing,
}

/// A trade site with one league, and at most one item for each search. As the real site,
/// it can refuse weighted searches to a player without a login.
#[derive(Debug, Default)]
struct FakeSite {
    requests: Mutex<Vec<TradeRequest>>,
    found: Mutex<Found>,
    weights_need_login: bool,
}

fn answer(status: u16, body: &Value) -> TradeAnswer {
    TradeAnswer {
        status,
        headers: Vec::new(),
        body: body.to_string(),
    }
}

impl FakeSite {
    fn requests(&self) -> Vec<TradeRequest> {
        self.requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl FakeSite {
    fn find(&self, found: Found) {
        *self.found.lock().unwrap_or_else(PoisonError::into_inner) = found;
    }

    fn found(&self) -> Found {
        *self.found.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl TradeTransport for FakeSite {
    fn send(&self, request: &TradeRequest) -> Result<TradeAnswer, TradeError> {
        self.requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(request.clone());
        let url = request.url.as_str();
        if url.ends_with("api/trade/data/leagues") {
            let leagues = json!({ "result": [
                { "id": "Standard", "realm": "pc" },
                { "id": "Keepers", "realm": "pc" },
                { "id": "Keepers", "realm": "xbox" },
            ] });
            return Ok(answer(200, &leagues));
        }
        let weighted = request
            .body
            .as_deref()
            .is_some_and(|body| body.contains("\"weight\""));
        if url.starts_with(&format!("{SITE}api/trade/search/"))
            && weighted
            && self.weights_need_login
        {
            let error = json!({ "error": { "code": 2, "message": "Query is too complex. Please reduce the amount of filters used.\nLogging in will increase this limit." } });
            return Ok(answer(400, &error));
        }
        if url.starts_with(&format!("{SITE}api/trade/search/")) {
            let ids: &[&str] = match self.found() {
                Found::Nothing => &[],
                Found::Helmet | Found::Ring => &["l1"],
            };
            return Ok(answer(
                200,
                &json!({ "id": "abc", "total": ids.len(), "result": ids }),
            ));
        }
        if url.starts_with(&format!("{SITE}api/trade/fetch/l1")) {
            let base = match self.found() {
                Found::Ring => "Iron Ring",
                Found::Helmet | Found::Nothing => "Iron Hat",
            };
            let listing = json!({ "result": [{
                "id": "l1",
                "listing": {
                    "price": { "amount": 3, "currency": "divine", "type": "~price" },
                    "whisper": "@seller Hi, I would like to buy your Doom Visor",
                    "account": { "name": "seller" },
                },
                "item": {
                    "rarity": "Rare",
                    "name": "Doom Visor",
                    "typeLine": base,
                    "ilvl": 80,
                    "explicitMods": ["+90 to maximum Life"],
                    "pseudoMods": ["Sum: 50"],
                },
            }] });
            return Ok(answer(200, &listing));
        }
        Ok(answer(404, &json!({})))
    }
}

/// The trade data of the tests: one life mod of helmets.
fn trade_data() -> Value {
    json!({
        "game": "poe1",
        "upstream_commit": "test",
        "query_mods": { "Explicit": { "1_Life": {
            "trade_id": "explicit.stat_3299347043",
            "text": "+# to maximum Life",
            "ranges": { "Helmet": [10, 49] },
        } } },
        "pseudo_stats": [],
        "stats": [],
        "wordings": [],
        "currency_names": {},
    })
}

/// `PoE` 1 game data with an Iron Hat and the trade data.
fn write_trade_data(fixture: &DesktopFixture) -> std::path::PathBuf {
    let mut iron_hat = item_base("Iron Hat", "Helmet", &["helmet", "armour", "default"]);
    iron_hat["armour"] = json!({
        "armour_min": 10, "armour_max": 10, "evasion_min": 0, "evasion_max": 0,
        "energy_shield_min": 0, "energy_shield_max": 0, "ward_min": 0, "ward_max": 0,
        "block_chance": 0, "movement_penalty": 0
    });
    let rings =
        ["Steel Ring", "Iron Ring"].map(|name| item_base(name, "Ring", &["ring", "default"]));
    let dir = write_poe1_data(fixture, json!({ "bases": [iron_hat, rings[0], rings[1]] }));
    let written = std::fs::write(dir.join("trade-poe1.json"), trade_data().to_string());
    assert!(written.is_ok(), "write the trade data");
    dir
}

/// The build of [`ITEMS_XML`] with a helmet of 30 life.
fn helmet_xml() -> String {
    ITEMS_XML
        .replace(
            "    <ItemSet id=\"1\">",
            "    <Item id=\"4\">Rarity: RARE\nOld Visor\nIron Hat\n+30 to maximum Life</Item>\n    <ItemSet id=\"1\">",
        )
        .replace(
            "<Slot name=\"Ring 1\" itemId=\"1\"/>",
            "<Slot name=\"Ring 1\" itemId=\"1\"/>\n      <Slot name=\"Helmet\" itemId=\"4\"/>",
        )
}

fn open_trade<'a>(
    label: &str,
    site: &Arc<FakeSite>,
    cx: &'a mut TestAppContext,
) -> Option<ItemsShell<'a>> {
    let trade: Arc<dyn TradeTransport> = site.clone();
    open_items_on(label, &helmet_xml(), write_trade_data, trade, cx)
}

#[gpui::test]
fn the_trade_search_finds_rates_and_equips_a_better_helmet(cx: &mut TestAppContext) {
    let site = Arc::new(FakeSite::default());
    let Some(mut shell) = open_trade("items_trade_search", &site, cx) else {
        return;
    };
    shell.choose_gear("Trade for these items…");
    let tab = shell.tab();
    assert!(tab.read_with(shell.cx, |tab, _| tab.dialog().is_some()));

    // The test build has no damage and no hit pool: weigh its life.
    shell.pick("trade-weight-stat", "Life");
    shell.click("trade-weight");
    shell.keys("1 enter");
    shell.click("trade-find-helmet");
    let requests = site.requests();
    let search = requests
        .iter()
        .find(|request| request.url.starts_with(&format!("{SITE}api/trade/search/")));
    // The challenge league comes first, and the search weighs the life of helmets.
    assert!(
        search.is_some_and(|request| request.url.ends_with("/Keepers")
            && request.body.as_deref().is_some_and(|body| {
                body.contains("\"weight\"") && body.contains("explicit.stat_3299347043")
            })),
        "{requests:?}"
    );

    shell.click("trade-page-helmet");
    assert_eq!(
        shell.cx.opened_url().as_deref(),
        Some("https://www.pathofexile.com/trade/search/Keepers/abc")
    );

    shell.click("trade-equip-helmet");
    let helmet = shell.build().and_then(|build| {
        let id = build.items.iter().find(|item| item.slot == "Helmet")?.id;
        build.all_items.into_iter().find(|item| item.id == id)
    });
    assert!(
        helmet.is_some_and(|item| item.raw.contains("+90 to maximum Life")),
        "the listing is equipped"
    );

    shell.click("trade-buy-helmet");
    let copied = shell.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(
        copied.as_deref(),
        Some("@seller Hi, I would like to buy your Doom Visor")
    );
}

#[gpui::test]
fn without_a_login_the_search_rates_the_items_with_the_best_mods(cx: &mut TestAppContext) {
    let site = Arc::new(FakeSite {
        weights_need_login: true,
        ..FakeSite::default()
    });
    let Some(mut shell) = open_trade("items_trade_count", &site, cx) else {
        return;
    };
    shell.choose_gear("Trade for these items…");
    shell.pick("trade-weight-stat", "Life");
    shell.click("trade-weight");
    shell.keys("1 enter");
    shell.click("trade-find-helmet");
    let requests = site.requests();
    assert!(
        requests.iter().any(|request| request
            .body
            .as_deref()
            .is_some_and(|body| body.contains("\"count\""))),
        "{requests:?}"
    );
    // Open search keeps the weighted search, which the site shows to a player who logs in.
    shell.click("trade-page-helmet");
    let page = shell.cx.opened_url().unwrap_or_default();
    assert!(
        page.starts_with("https://www.pathofexile.com/trade/search/Keepers/"),
        "{page}"
    );
    assert!(!page.ends_with("/abc"), "{page}");
    shell.click("trade-equip-helmet");
    let equipped = shell.build().is_some_and(|build| {
        build.all_items.iter().any(|item| {
            item.raw.contains("+90 to maximum Life")
                && build
                    .items
                    .iter()
                    .any(|slot| slot.slot == "Helmet" && slot.id == item.id)
        })
    });
    assert!(equipped, "the listing is equipped");
}

#[gpui::test]
fn search_trade_opens_buy_similar_and_its_search(cx: &mut TestAppContext) {
    let site = Arc::new(FakeSite::default());
    let Some(mut shell) = open_trade("items_buy_similar", &site, cx) else {
        return;
    };
    let tab = shell.tab();
    let menu = tab.update(shell.cx, |tab, cx| {
        tab.item_menu(&HoverPlace::Slot("Helmet".to_owned()), cx)
    });
    assert!(choose(&menu, "Search trade", shell.cx));
    assert!(tab.read_with(shell.cx, |tab, _| tab.dialog().is_some()));
    shell.click("buy-similar-open");
    let url = shell.cx.opened_url().unwrap_or_default();
    assert!(
        url.starts_with("https://www.pathofexile.com/trade/search/Keepers/"),
        "{url}"
    );
    let copied = shell.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some(url.as_str()));
}

#[gpui::test]
fn the_list_shows_what_the_trade_search_found_for_a_slot(cx: &mut TestAppContext) {
    let site = Arc::new(FakeSite::default());
    let Some(mut shell) = open_trade("items_trade_list", &site, cx) else {
        return;
    };
    let row = "upgrade-row-Doom Visor, Iron Hat";
    shell.click("slot-Helmet");
    shell.pick("upgrade-from", "trade");
    assert!(shell.cx.debug_bounds(row).is_none());

    shell.click("selected-trade");
    shell.pick("trade-weight-stat", "Life");
    shell.click("trade-weight");
    shell.keys("1 enter");
    shell.click("trade-find-helmet");
    shell.keys("escape");
    let tab = shell.tab();
    assert!(tab.read_with(shell.cx, |tab, _| tab.dialog().is_none()));

    shell.click("upgrade-equip-Doom Visor, Iron Hat");
    let helmet = shell.item_in("Helmet");
    let equipped = shell.build().is_some_and(|build| {
        build
            .all_items
            .iter()
            .any(|item| Some(item.id) == helmet && item.raw.contains("+90 to maximum Life"))
    });
    assert!(equipped, "the listing is equipped");

    shell.click("slot-Ring 1");
    assert!(
        shell.cx.debug_bounds(row).is_none(),
        "a helmet does not fit a ring slot"
    );
}

/// Finds a helmet for the "Helmet" slot, whose base no database item has, and leaves the dialog
/// open.
fn find_helmet(shell: &mut ItemsShell<'_>) {
    shell.click("slot-Helmet");
    shell.click("selected-trade");
    shell.pick("trade-weight-stat", "Life");
    shell.click("trade-weight");
    shell.keys("1 enter");
    shell.click("trade-find-helmet");
}

#[gpui::test]
fn a_trade_result_has_its_item_type_and_drags_to_its_slot(cx: &mut TestAppContext) {
    let site = Arc::new(FakeSite::default());
    let Some(mut shell) = open_trade("items_trade_drag", &site, cx) else {
        return;
    };
    let row = "upgrade-row-Doom Visor, Iron Hat";
    find_helmet(&mut shell);
    shell.keys("escape");
    shell.click("upgrade-filters");
    shell.pick("upgrade-type", "helmet");
    shell.drag(row, "slot-Helmet");
    let helmet = shell.item_in("Helmet");
    assert!(
        helmet.is_some_and(|id| id != 4),
        "the listing replaces the old helmet: {helmet:?}"
    );
}

#[gpui::test]
fn a_new_search_that_finds_nothing_clears_the_results(cx: &mut TestAppContext) {
    let site = Arc::new(FakeSite::default());
    let Some(mut shell) = open_trade("items_trade_empty", &site, cx) else {
        return;
    };
    find_helmet(&mut shell);
    let listed = |shell: &mut ItemsShell<'_>| {
        browser(shell).read_with(shell.cx, |upgrades, _| {
            upgrades.items(UpgradeSource::Trade).len()
        })
    };
    for found in [Found::Nothing, Found::Ring] {
        site.find(Found::Helmet);
        shell.click("trade-find-helmet");
        assert_eq!(listed(&mut shell), 1);
        site.find(found);
        shell.click("trade-find-helmet");
        assert_eq!(listed(&mut shell), 0, "{found:?}");
    }
}

#[gpui::test]
fn a_search_of_the_same_item_starts_with_the_settings_of_the_last_one(cx: &mut TestAppContext) {
    let site = Arc::new(FakeSite::default());
    let Some(mut shell) = open_trade("items_trade_settings", &site, cx) else {
        return;
    };
    // The weight of life, without which the test build has nothing to search for.
    find_helmet(&mut shell);
    shell.keys("escape");
    let searches_again = |shell: &mut ItemsShell<'_>| {
        let before = site.requests().len();
        shell.click("slot-Helmet");
        shell.click("selected-trade");
        shell.click("trade-find-helmet");
        site.requests().len() > before
    };
    assert!(searches_again(&mut shell), "the weight is kept");
    shell.click("trade-equip-helmet");
    shell.keys("escape");
    assert!(!searches_again(&mut shell), "another helmet resets it");
}
