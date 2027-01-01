//! Tests for the groups of both games and their prices, with the shipped game data.

use std::collections::HashSet;
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use pob_build::CancelToken;
use pob_fixtures::{DesktopFixture, workspace_data_dir};
use pob_trade::{
    CurrencyPrice, PriceCurrency, TradeAnswer, TradeClient, TradeClock, TradeError, TradeRequest,
    TradeTransport,
};

use super::*;
use crate::assets::AssetStore;
use crate::import::TransferError;
use crate::poe_ninja::prices::{NinjaAnswer, PoeNinjaPrices, PoeNinjaSource};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const GAMES: [Game; 2] = [Game::Poe1, Game::Poe2];

fn sessions(folder: &DesktopFixture) -> Sessions {
    let sessions = Sessions::new(folder.root(), AssetStore::default());
    for game in GAMES {
        sessions.assets().set_data_dir(game, &workspace_data_dir());
    }
    sessions.load_game_data(&Ok(workspace_data_dir()));
    sessions
}

/// The groups that an item with the lines `class`, `rarity` and `names` opens.
fn groups(
    sessions: &Sessions,
    game: Game,
    (class, rarity, names): (&str, &str, &str),
) -> Result<Vec<RelatedGroup>, Box<dyn std::error::Error>> {
    let text = format!("Item Class: {class}\nRarity: {rarity}\n{names}\n--------\nItem Level: 84");
    let item = sessions.read_game_item(game, &text).ok_or("not an item")?;
    Ok(sessions.related_items(game, &item))
}

fn titles(groups: &[RelatedGroup]) -> Vec<&str> {
    groups.iter().map(|group| group.title).collect()
}

/// A stack of currency named `name`.
const fn currency(name: &str) -> (&str, &str, &str) {
    ("Stackable Currency", "Currency", name)
}

#[test]
fn each_name_is_an_item_with_a_known_price_source() -> TestResult {
    let folder = DesktopFixture::new("related_names")?;
    let sessions = sessions(&folder);
    for game in GAMES {
        let file = group_file(game);
        let loaded = sessions.game_data();
        let data = loaded.games().iter().find(|data| data.game == game);
        let uniques = &data.ok_or("no data")?.data.uniques;
        let trade = loaded.trade(game, sessions.assets().data_dir(game).as_deref())?;
        let on_exchange: HashSet<&str> =
            trade.currency_names.values().map(String::as_str).collect();
        let has_source = |name: &str| {
            on_exchange.contains(name)
                || uniques
                    .iter()
                    .any(|unique| is_same_name(&unique.name, name))
        };
        let mut names = HashSet::new();
        for group in &file.groups {
            names.extend(group.items.iter().map(String::as_str));
            names.extend(group.leads_to.iter().map(|entry| entry.parts().0));
        }
        for name in &names {
            assert!(
                has_source(name) || file.others.contains_key(*name),
                "{game}: add {name} to `others`, or correct its name"
            );
        }
        for name in file.others.keys() {
            assert!(names.contains(name.as_str()), "{game}: no group has {name}");
            assert!(
                !has_source(name),
                "{game}: {name} needs no entry in `others`"
            );
        }
    }
    Ok(())
}

#[test]
fn each_group_has_its_own_title_and_an_item() {
    for game in GAMES {
        let mut titles = HashSet::new();
        for group in &group_file(game).groups {
            assert!(titles.insert(&group.title), "{game}: {}", group.title);
            assert!(!group.items.is_empty(), "{game}: {}", group.title);
        }
    }
}

#[test]
fn a_boss_key_shows_the_other_keys_and_the_drops() -> TestResult {
    let folder = DesktopFixture::new("related_boss")?;
    let sessions = sessions(&folder);
    let found = groups(&sessions, Game::Poe2, currency("Ancient Crisis Fragment"))?;
    assert_eq!(titles(&found), ["The Arbiter of Ash"]);
    let keys: Vec<_> = found[0]
        .items
        .iter()
        .map(|key| (key.name, key.is_checked))
        .collect();
    assert_eq!(
        keys,
        [
            ("Ancient Crisis Fragment", true),
            ("Weathered Crisis Fragment", false),
            ("Faded Crisis Fragment", false),
        ]
    );
    let drops = &found[0].leads_to;
    let prism = drops.iter().find(|drop| drop.name == "Prism of Belief");
    let prism = prism.ok_or("no Prism of Belief")?;
    assert_eq!(prism.rarity, GameItemRarity::Unique);
    assert_eq!(prism.unidentified, Some(Unidentified::FromLevel(84)));
    assert!(prism.art.is_some());
    let gem = drops.iter().find(|drop| drop.name == "Arbiter's Ignition");
    assert_eq!(gem.map(|gem| gem.rarity), Some(GameItemRarity::Gem));

    // The drops do not open the group of their boss.
    let jewel = ("Jewels", "Unique", "Prism of Belief\nDiamond");
    assert_eq!(groups(&sessions, Game::Poe2, jewel)?, []);
    assert_eq!(
        groups(&sessions, Game::Poe1, currency("Ancient Crisis Fragment"))?,
        []
    );
    Ok(())
}

#[test]
fn an_item_opens_each_of_its_groups() -> TestResult {
    let folder = DesktopFixture::new("related_groups")?;
    let sessions = sessions(&folder);
    let flesh = groups(&sessions, Game::Poe1, currency("Flesh of Xesht"))?;
    assert!(flesh.len() > 1, "{:?}", titles(&flesh));

    let blighted = ("Maps", "Normal", "Blighted Map (Tier 14)");
    let blighted = groups(&sessions, Game::Poe1, blighted)?;
    assert_eq!(titles(&blighted), ["Blighted Map"]);
    assert!(!blighted[0].items[0].is_checked, "the price is for tier 16");
    Ok(())
}

#[test]
fn the_groups_of_a_set_open_together_with_the_group_of_the_item_first() -> TestResult {
    let folder = DesktopFixture::new("related_set")?;
    let sessions = sessions(&folder);
    let groups_of = |title: &str| {
        let mut entries = group_file(Game::Poe2).groups.iter();
        entries.find(|group| group.title == title)
    };
    let jade = groups_of("The Jade Isles").ok_or("no Jade Isles")?;
    let found = groups(&sessions, Game::Poe2, currency(&jade.items[0]))?;
    let found = titles(&found);
    assert_eq!(found[0], "The Jade Isles");
    assert_eq!(found.len(), 4, "{found:?}");
    Ok(())
}

#[test]
fn a_foulborn_unique_item_has_the_groups_of_the_normal_one() -> TestResult {
    let folder = DesktopFixture::new("related_foulborn")?;
    let sessions = sessions(&folder);
    let of = |names| groups(&sessions, Game::Poe1, ("Body Armours", "Unique", names));
    let normal = of("Skin of the Loyal\nSimple Robe")?;
    assert_ne!(normal, []);
    assert_eq!(of("Foulborn Skin of the Loyal\nSimple Robe")?, normal);
    Ok(())
}

#[test]
fn unidentified_copies_are_searched_from_the_level_of_the_boss() -> TestResult {
    let folder = DesktopFixture::new("related_search")?;
    let sessions = sessions(&folder);
    let hidden = json!({ "option": "false" });
    let only_hidden = json!({ "misc_filters": { "filters": { "identified": hidden } } });
    for (game, key, drop, filters) in [
        (
            Game::Poe2,
            "Sevira's First Signet",
            "Pale Sovereign's Demand",
            json!({
                "type_filters": { "filters": { "ilvl": { "min": 82 } } },
                "misc_filters": { "filters": { "identified": hidden } },
            }),
        ),
        // The Elder drops a cheaper one than the Uber Elder.
        (
            Game::Poe1,
            "Fragment of Eradication",
            "Watcher's Eye",
            json!({ "misc_filters": { "filters": {
                "identified": hidden, "ilvl": { "min": 85 },
            } } }),
        ),
        (
            Game::Poe1,
            "Fragment of Knowledge",
            "Watcher's Eye",
            json!({ "misc_filters": { "filters": {
                "identified": hidden, "ilvl": { "min": 86 },
            } } }),
        ),
        // The item level does not change the price.
        (Game::Poe2, "Simulacrum", "Voices", only_hidden.clone()),
        // An unidentified copy can become each variant, so it is not a price of one variant.
        (Game::Poe1, "Simulacrum", "Voices", only_hidden.clone()),
    ] {
        let found = groups(&sessions, game, currency(key))?;
        let drops = found.iter().flat_map(|group| &group.leads_to);
        let searches: Vec<_> = drops
            .filter_map(|drop| Some((drop.variant, drop.unidentified_search(game)?)))
            .collect();
        let [(None, search)] = &searches[..] else {
            return Err(format!("{key}: {searches:?}").into());
        };
        let query = &search["query"];
        assert_eq!(query["name"], drop, "{key}");
        assert_eq!(query["status"]["option"], "securable");
        assert_eq!(query["filters"], filters, "{key}");
    }
    Ok(())
}

/// The trade site and poe.ninja, with the prices of one key and one drop.
#[derive(Default)]
struct Sites {
    refuses: bool,
    exchange_requests: AtomicU32,
    ninja_requests: Mutex<Vec<String>>,
    now: AtomicI64,
}

impl TradeTransport for Sites {
    fn send(&self, _: &TradeRequest) -> Result<TradeAnswer, TradeError> {
        self.exchange_requests.fetch_add(1, Ordering::SeqCst);
        // 10 Ancient Crisis Fragments for 40 Divine Orbs of 300 Exalted Orbs each.
        let (key, divine, exalted) = (
            "Metadata/Items/Pinnacle/BurningMonolithKey1",
            "Metadata/Items/Currency/CurrencyModValues",
            "Metadata/Items/Currency/CurrencyAddModToRare",
        );
        let markets = json!([
            { "league": "Covens", "market_pair": [key, divine],
              "volume_traded": { key: 10, divine: 40 } },
            { "league": "Covens", "market_pair": [divine, exalted],
              "volume_traded": { divine: 1, exalted: 300 } },
        ]);
        Ok(TradeAnswer {
            status: if self.refuses { 403 } else { 200 },
            headers: Vec::new(),
            body: json!({ "markets": markets }).to_string(),
        })
    }
}

impl PoeNinjaSource for Sites {
    fn get(&self, url: &str, _: Option<&str>) -> Result<NinjaAnswer, TransferError> {
        let mut requests = self
            .ninja_requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        requests.push(url.to_owned());
        let body = if url.ends_with("leagues") {
            r#"[{"id": "Covens", "name": "Covens"}]"#
        } else {
            r#"{"lines": []}"#
        };
        Ok(NinjaAnswer {
            status: if self.refuses { 500 } else { 200 },
            etag: None,
            body: body.to_owned(),
        })
    }
}

impl TradeClock for Sites {
    fn now(&self) -> i64 {
        self.now.load(Ordering::SeqCst)
    }

    fn sleep(&self, _: Duration) {}
}

/// Items by name, with their prices.
type NamedPrices = Vec<(&'static str, Option<CurrencyPrice>)>;

/// The prices of the group of the Arbiter of Ash.
fn arbiter_prices(
    label: &str,
    sites: &Arc<Sites>,
) -> Result<NamedPrices, Box<dyn std::error::Error>> {
    let folder = DesktopFixture::new(label)?;
    let sessions = sessions(&folder);
    let found = groups(&sessions, Game::Poe2, currency("Ancient Crisis Fragment"))?;
    let items: Vec<RelatedItem> = found
        .into_iter()
        .flat_map(|group| group.items.into_iter().chain(group.leads_to))
        .collect();
    let exchange = TradeClient::new(Game::Poe2, sites.clone(), sites.clone());
    let ninja = PoeNinjaPrices::new(sites.clone(), sites.clone(), folder.root());
    let sites = RelatedPriceSites {
        exchange: &exchange,
        ninja: &ninja,
        league: "Covens",
    };
    let mut prices = Vec::new();
    sessions.related_prices(sites, &items, &CancelToken::new(), |index, price| {
        prices.push((items[index].name, price));
    });
    assert_eq!(prices.len(), items.len(), "each item gets an answer");
    Ok(prices)
}

#[test]
fn the_prices_come_from_one_request_for_each_file() -> TestResult {
    let sites = Arc::new(Sites {
        now: AtomicI64::new(2 * 60 * 60),
        ..Sites::default()
    });
    let prices = arbiter_prices("related_prices", &sites)?;
    let (name, price) = prices[0];
    assert_eq!(name, "Ancient Crisis Fragment");
    let price = price.ok_or("no price")?;
    assert_eq!(price.currency, PriceCurrency::Divine);
    assert!((price.amount - 4.0).abs() < 1e-9);
    assert_eq!(prices[1], ("Weathered Crisis Fragment", None));

    assert_eq!(sites.exchange_requests.load(Ordering::SeqCst), 1);
    let urls = sites
        .ninja_requests
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let once: HashSet<&String> = urls.iter().collect();
    assert_eq!(once.len(), urls.len(), "{urls:?}");
    Ok(())
}

#[test]
fn a_site_with_an_error_gets_no_more_requests() -> TestResult {
    let sites = Arc::new(Sites {
        refuses: true,
        now: AtomicI64::new(2 * 60 * 60),
        ..Sites::default()
    });
    let prices = arbiter_prices("related_refused", &sites)?;
    assert!(prices.iter().all(|(_, price)| price.is_none()));
    assert_eq!(sites.exchange_requests.load(Ordering::SeqCst), 1);
    let urls = sites
        .ninja_requests
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    assert_eq!(urls.len(), 1, "{urls:?}");
    Ok(())
}
