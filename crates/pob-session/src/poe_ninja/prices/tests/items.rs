//! Which price of the saved overviews an item gets.

use pob_trade::PriceCurrency;

use super::*;
use crate::views::items::clipboard::game_item::{GameItem, GameItemRarity, GameItemState};

/// The price of `item` in Covens, from the overview `body` of the type `kind`.
pub(super) fn price(
    game: Game,
    kind: &'static str,
    body: &str,
    item: &NinjaItem<'_>,
) -> Result<Option<NinjaPrice>, NinjaPriceError> {
    let ninja = FakeNinja::new(&[("/economy/leagues", LEAGUES), (kind, body)]);
    Folder::new().prices(&ninja).price(game, "Covens", item)
}

/// What the price of the saved item `text` depends on.
fn item_of(game: Game, text: &str, check: fn(Option<NinjaItem<'_>>) -> bool) -> bool {
    GameItem::read(text, None).is_some_and(|item| check(NinjaItem::of(game, &item)))
}

macro_rules! saved_item {
    ($path:literal) => {
        include_str!(concat!(
            "../../../import/trade/price_check/tests/fixtures/",
            $path
        ))
    };
}

pub(super) fn amount(price: Option<NinjaPrice>) -> Option<(f64, PriceCurrency)> {
    price.map(|found| (found.price.amount, found.price.currency))
}

fn accessory<'a>(name: &'a str, base_type: &'a str) -> NinjaItem<'a> {
    NinjaItem::Unique {
        item_class: "Belts",
        name,
        base_type,
        links: 0,
        corrupted: false,
    }
}

fn poe1_accessory(name: &str, base: &str) -> Result<Option<NinjaPrice>, NinjaPriceError> {
    price(
        Game::Poe1,
        "?league=Covens&type=UniqueAccessory",
        include_str!("../fixtures/poe1-accessories.json"),
        &accessory(name, base),
    )
}

#[test]
fn a_unique_item_has_a_price_a_change_and_a_page() -> TestResult {
    let expected = NinjaPrice {
        price: CurrencyPrice {
            amount: 62.0,
            currency: PriceCurrency::Divine,
        },
        trend: [0.0, -1.61, -3.99, -7.54, -9.93, -10.04, -13.26]
            .map(Some)
            .to_vec(),
        page: "https://poe.ninja/poe1/economy/covens/unique-accessories/headhunter-leather-belt"
            .to_owned(),
    };
    assert_eq!(
        poe1_accessory("Headhunter", "Leather Belt")?,
        Some(expected)
    );
    let cheap = poe1_accessory("Ventor's Gamble", "Gold Ring")?;
    assert_eq!(amount(cheap), Some((1.0, PriceCurrency::Chaos)));
    Ok(())
}

#[test]
fn an_item_of_a_list_has_the_lowest_price_of_its_variants() -> TestResult {
    let lowest = |name, variant| {
        let body = include_str!("../fixtures/poe1-accessories.json");
        let ninja = FakeNinja::new(&[
            ("/economy/leagues", LEAGUES),
            ("?league=Covens&type=UniqueAccessory", body),
        ]);
        let listed = ListedItem {
            kind: "UniqueAccessory",
            name,
            variant,
        };
        let found = Folder::new()
            .prices(&ninja)
            .lowest_price(Game::Poe1, "Covens", &listed)?;
        Ok::<_, NinjaPriceError>(found.map(|found| (found.amount, found.currency)))
    };
    let divines = |amount| Some((amount, PriceCurrency::Divine));
    assert_eq!(lowest("Headhunter", None)?, divines(62.0));
    assert_eq!(lowest("Mageblood", None)?, divines(40.0));
    assert_eq!(lowest("Mageblood", Some("4 Flasks"))?, divines(230.0));
    assert_eq!(lowest("Mageblood", Some("9 Flasks"))?, None);
    assert_eq!(lowest("Not An Item", None)?, None);
    Ok(())
}

#[test]
fn a_unique_item_with_unknown_differences_has_no_price() -> TestResult {
    // The price of a Mageblood depends on its number of flasks.
    assert_eq!(poe1_accessory("Mageblood", "Heavy Belt")?, None);
    assert_eq!(poe1_accessory("Foulborn Headhunter", "Leather Belt")?, None);
    assert_eq!(poe1_accessory("Not An Item", "Leather Belt")?, None);
    Ok(())
}

#[test]
fn poe2_prices_are_converted_from_the_primary_currency() -> TestResult {
    let belts = |name, base_type| {
        price(
            Game::Poe2,
            "?league=Covens&type=UniqueAccessories",
            include_str!("../fixtures/poe2-accessories.json"),
            &accessory(name, base_type),
        )
    };
    let mageblood = belts("Mageblood", "Utility Belt")?;
    assert_eq!(amount(mageblood), Some((465.0, PriceCurrency::Divine)));
    let astramentis = belts("Astramentis", "Stellar Amulet")?;
    assert_eq!(
        amount(astramentis),
        Some((0.999 * 376.8, PriceCurrency::Exalted))
    );
    Ok(())
}

#[test]
fn a_poe2_unique_item_needs_the_same_base_type_and_corruption() -> TestResult {
    let jewel = |name, base_type, corrupted| {
        let item = NinjaItem::Unique {
            item_class: "Jewels",
            name,
            base_type,
            links: 0,
            corrupted,
        };
        price(
            Game::Poe2,
            "?league=Covens&type=UniqueJewels",
            include_str!("../fixtures/poe2-jewels.json"),
            &item,
        )
        .map(amount)
    };
    let divines = |amount| Some((amount, PriceCurrency::Divine));
    assert_eq!(jewel("Grand Spectrum", "Sapphire", false)?, divines(13.0));
    assert_eq!(jewel("Voices", "Sapphire", true)?, divines(438.6));
    assert_eq!(jewel("Voices", "Sapphire", false)?, None);
    Ok(())
}

#[test]
fn only_five_and_six_links_have_their_own_price() -> TestResult {
    let line = |links: &str, chaos: u32| {
        format!(
            r#"{{"name": "Voidforge", "baseType": "Infernal Sword", "chaosValue": {chaos},
                "detailsId": "voidforge"{links}}}"#
        )
    };
    let body = format!(
        r#"{{"lines": [{}, {}]}}"#,
        line("", 10),
        line(r#", "links": 6"#, 90)
    );
    let sword = |links| {
        let item = NinjaItem::Unique {
            item_class: "Two Hand Swords",
            name: "Voidforge",
            base_type: "Infernal Sword",
            links,
            corrupted: true,
        };
        price(Game::Poe1, "?league=Covens&type=UniqueWeapon", &body, &item).map(amount)
    };
    let chaos = |amount| Some((amount, PriceCurrency::Chaos));
    assert_eq!(sword(0)?, chaos(10.0));
    assert_eq!(sword(4)?, chaos(10.0));
    assert_eq!(sword(5)?, None);
    assert_eq!(sword(6)?, chaos(90.0));
    Ok(())
}

#[test]
fn a_gem_needs_the_same_level_quality_and_corruption() -> TestResult {
    let gem = |level, quality, corrupted| {
        let item = NinjaItem::Gem {
            name: "Awakened Enlighten Support",
            level,
            quality,
            corrupted,
        };
        price(
            Game::Poe1,
            "?league=Covens&type=SkillGem",
            include_str!("../fixtures/poe1-gems.json"),
            &item,
        )
        .map(amount)
    };
    let divines = |amount| Some((amount, PriceCurrency::Divine));
    assert_eq!(gem(4, 0, false)?, divines(178.7));
    assert_eq!(gem(4, 0, true)?, divines(35.0));
    assert_eq!(gem(3, 20, true)?, divines(18.8));
    assert_eq!(gem(3, 0, true)?, None);
    assert_eq!(gem(2, 0, false)?, None);
    Ok(())
}

#[test]
fn a_unique_item_with_a_price_for_each_variant_has_no_price() -> TestResult {
    // The line without a variant is not the price of each cluster jewel with this name.
    let body = r#"{"lines": [
        {"name": "Voices", "baseType": "Large Cluster Jewel", "chaosValue": 354568,
            "detailsId": "voices"},
        {"name": "Voices", "baseType": "Large Cluster Jewel", "variant": "7 passives",
            "chaosValue": 0.43, "detailsId": "voices-7-passives"}
    ]}"#;
    let voices = NinjaItem::Unique {
        item_class: "Jewels",
        name: "Voices",
        base_type: "Large Cluster Jewel",
        links: 0,
        corrupted: false,
    };
    let kind = "?league=Covens&type=UniqueJewel";
    assert_eq!(price(Game::Poe1, kind, body, &voices)?, None);
    Ok(())
}

#[test]
fn a_transfigured_vaal_gem_has_its_own_price() -> TestResult {
    let body = r#"{"lines": [
        {"name": "Vaal Arc", "gemLevel": 21, "gemQuality": 20, "corrupted": true,
            "chaosValue": 1, "detailsId": "vaal-arc"},
        {"name": "Vaal Arc (Arc of Surging)", "gemLevel": 21, "gemQuality": 20, "corrupted": true,
            "chaosValue": 800, "detailsId": "vaal-arc-arc-of-surging"}
    ]}"#;
    let arc = saved_item!("poe1/gem_vaal.txt");
    let surging = arc.replacen("\nArc", "\nArc of Surging", 1);
    for (text, chaos) in [(arc, 1.0), (surging.as_str(), 800.0)] {
        let data = pob_fixtures::shipped_bundle(Game::Poe1)?;
        let item = GameItem::read(text, Some(data)).ok_or("no item")?;
        let gem = NinjaItem::of(Game::Poe1, &item).ok_or("no gem")?;
        let found = price(Game::Poe1, "?league=Covens&type=SkillGem", body, &gem)?;
        assert_eq!(amount(found), Some((chaos, PriceCurrency::Chaos)), "{text}");
    }
    Ok(())
}

#[test]
fn a_base_needs_the_same_item_level_and_influences() -> TestResult {
    use GameItemState::{Crusader, Elder, Warlord};
    let base = |item_level, states: &[GameItemState], corrupted| {
        let item = NinjaItem::Base {
            base_type: "Vaal Regalia",
            item_level,
            states,
            corrupted,
        };
        price(
            Game::Poe1,
            "?league=Covens&type=BaseType",
            include_str!("../fixtures/poe1-bases.json"),
            &item,
        )
        .map(amount)
    };
    let divines = |amount| Some((amount, PriceCurrency::Divine));
    let chaos = |amount| Some((amount, PriceCurrency::Chaos));
    assert_eq!(base(86, &[], false)?, chaos(6.0));
    assert_eq!(base(85, &[], false)?, chaos(1.0));
    assert_eq!(base(84, &[], false)?, None);
    // One price is for item level 86 and all higher levels.
    assert_eq!(base(100, &[Elder], false)?, divines(5.0));
    assert_eq!(base(86, &[Warlord, Crusader], false)?, divines(10.0));
    assert_eq!(base(86, &[Warlord], false)?, None);
    assert_eq!(base(86, &[], true)?, None);
    Ok(())
}

#[test]
fn a_map_with_a_boss_has_its_own_price() -> TestResult {
    let map = |base_type, boss| {
        price(
            Game::Poe1,
            "?league=Covens&type=Map",
            include_str!("../fixtures/poe1-maps.json"),
            &NinjaItem::Map { base_type, boss },
        )
        .map(amount)
    };
    let chaos = |amount| Some((amount, PriceCurrency::Chaos));
    assert_eq!(map("Map (Tier 16)", None)?, chaos(4.1));
    assert_eq!(map("Map (Tier 16)", Some("The Purifier"))?, chaos(5.7));
    assert_eq!(map("Vaal Temple Map", Some("Baran"))?, chaos(94.0));
    assert_eq!(map("Map (Tier 16)", Some("The Elder"))?, None);
    Ok(())
}

#[test]
fn a_beast_has_the_price_of_its_species() -> TestResult {
    let body = r#"{"lines": [
        {"name": "Fenumal Plagued Arachnid", "baseType": "Spiders|Arachnids|The Caverns",
         "chaosValue": 196.4, "divineValue": 1.0, "detailsId": "fenumal-plagued-arachnid"},
        {"name": "Vivid Vulture", "baseType": "Vultures|Avians|The Sands",
         "chaosValue": 89.7, "divineValue": 0.46, "detailsId": "vivid-vulture"}
    ]}"#;
    let text = saved_item!("poe1/beast.txt");
    let beast = GameItem::read(text, None).ok_or("not an item")?;
    let item = NinjaItem::of(Game::Poe1, &beast).ok_or("no price")?;
    let found = price(Game::Poe1, "?league=Covens&type=Beast", body, &item)?;
    let found = found.ok_or("no line")?;
    assert_eq!(
        found.page,
        "https://poe.ninja/poe1/economy/covens/beasts/vivid-vulture"
    );
    assert_eq!(amount(Some(found)), Some((89.7, PriceCurrency::Chaos)));
    assert!(item_of(
        Game::Poe1,
        saved_item!("poe1/beast_unique.txt"),
        |item| item.is_some()
    ));
    Ok(())
}

#[test]
fn a_tablet_needs_the_same_rarity() -> TestResult {
    let body = r#"{
        "core": {"primary": "divine", "rates": {"exalted": 400.0}},
        "lines": [
            {"name": "Breach Tablet", "variant": "Normal", "primaryValue": 0.01,
             "detailsId": "breach-normal"},
            {"name": "Breach Tablet", "variant": "Rare", "primaryValue": 0.02,
             "detailsId": "breach-rare"}
        ]
    }"#;
    let tablet = |rarity| {
        let item = NinjaItem::Tablet {
            base_type: "Breach Tablet",
            rarity,
            corrupted: false,
        };
        price(
            Game::Poe2,
            "?league=Covens&type=PrecursorTablets",
            body,
            &item,
        )
        .map(amount)
    };
    let exalted = |amount| Some((amount, PriceCurrency::Exalted));
    assert_eq!(tablet(GameItemRarity::Normal)?, exalted(4.0));
    assert_eq!(tablet(GameItemRarity::Rare)?, exalted(8.0));
    assert_eq!(tablet(GameItemRarity::Magic)?, None);
    Ok(())
}

#[test]
fn a_price_of_one_day_has_no_change() -> TestResult {
    let body = r#"{"lines": [{"name": "A", "chaosValue": 1, "detailsId": "a",
        "sparkLine": {"totalChange": 0, "data": [null, 0]}}]}"#;
    let kind = "?league=Covens&type=UniqueAccessory";
    let found = price(Game::Poe1, kind, body, &accessory("A", "B"))?;
    let found = found.ok_or("no price")?;
    assert_eq!((found.change(), found.trend), (None, Vec::new()));
    Ok(())
}

#[test]
fn the_change_is_the_one_of_the_last_day_with_a_price() -> TestResult {
    let body = r#"{"lines": [{"name": "A", "chaosValue": 1, "detailsId": "a",
        "sparkLine": {"totalChange": 4, "data": [0, null, 4, null]}}]}"#;
    let kind = "?league=Covens&type=UniqueAccessory";
    let found = price(Game::Poe1, kind, body, &accessory("A", "B"))?;
    let found = found.ok_or("no price")?;
    assert_eq!(found.change(), Some(4.0));
    assert_eq!(found.trend, [Some(0.0), None, Some(4.0), None]);
    Ok(())
}

#[test]
fn a_type_that_poe_ninja_does_not_have_makes_no_request() -> TestResult {
    let ninja = FakeNinja::new(&[]);
    let folder = Folder::new();
    let gem = NinjaItem::Gem {
        name: "Fireball",
        level: 20,
        quality: 20,
        corrupted: false,
    };
    assert_eq!(
        folder.prices(&ninja).price(Game::Poe2, "Standard", &gem)?,
        None
    );
    assert_eq!(ninja.requests(), []);
    Ok(())
}

#[test]
fn an_item_of_the_game_tells_what_its_price_depends_on() {
    let belt = saved_item!("poe1/unique_belt.txt");
    assert!(item_of(Game::Poe1, belt, |item| {
        matches!(
            item,
            Some(NinjaItem::Unique {
                name: "Headhunter",
                ..
            })
        )
    }));
    let map = saved_item!("poe1/map.txt");
    assert!(item_of(Game::Poe1, map, |item| {
        item == Some(NinjaItem::Map {
            base_type: "Map (Tier 16)",
            boss: None,
        })
    }));
    let guardian = map.replace(
        "Item Level: 84",
        "Map is occupied by The Purifier (implicit)",
    );
    assert!(item_of(Game::Poe1, &guardian, |item| {
        matches!(
            item,
            Some(NinjaItem::Map {
                boss: Some("The Purifier"),
                ..
            })
        )
    }));
    let gem = saved_item!("poe1/gem.txt");
    let is_gem = |item: Option<NinjaItem<'_>>| matches!(item, Some(NinjaItem::Gem { .. }));
    assert!(item_of(Game::Poe1, gem, is_gem));
    let base = saved_item!("poe1/base.txt").replace("B-B-B-B-B", "B-B-B-B B");
    let is_base = |item: Option<NinjaItem<'_>>| matches!(item, Some(NinjaItem::Base { .. }));
    assert!(item_of(Game::Poe1, &base, is_base));
    let tablet = saved_item!("poe2/tablet.txt");
    let is_tablet = |item: Option<NinjaItem<'_>>| matches!(item, Some(NinjaItem::Tablet { .. }));
    assert!(item_of(Game::Poe2, tablet, is_tablet));
}

#[test]
fn an_item_with_a_price_that_depends_on_its_mods_has_none() {
    for (game, text) in [
        (Game::Poe1, saved_item!("poe1/rare_ring.txt")),
        (Game::Poe1, saved_item!("poe1/unidentified.txt")),
        (Game::Poe2, saved_item!("poe2/rare_ring.txt")),
        (Game::Poe2, saved_item!("poe2/base.txt")),
    ] {
        assert!(item_of(game, text, |item| item.is_none()), "{text}");
    }
}

#[test]
fn an_item_that_poe_ninja_does_not_tell_apart_has_none() {
    let belt = saved_item!("poe1/unique_belt.txt");
    let base = saved_item!("poe1/base.txt");
    let is_none = |item: Option<NinjaItem<'_>>| item.is_none();
    for text in [
        belt.replace("Headhunter", "Forbidden Flame"),
        format!("{belt}--------\nMirrored\n"),
        format!("{}--------\nMirrored\n", base.replace("B-B-B-B-B", "B B")),
        base.to_owned(),
    ] {
        assert!(item_of(Game::Poe1, &text, is_none), "{text}");
    }
}

#[test]
fn a_viscera_has_no_price_of_a_base() {
    let text = saved_item!("poe1/viscera_greater.txt");
    assert!(item_of(Game::Poe1, text, |item| item.is_none()));
}
