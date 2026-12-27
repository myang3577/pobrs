//! Which price of the saved overviews an item gets.

use pob_trade::PriceCurrency;

use super::*;
use crate::views::items::clipboard::game_item::GameItemRarity;

/// The price of `item` in Covens, from the overview `body` of the type `kind`.
fn price(
    game: Game,
    kind: &'static str,
    body: &str,
    item: &NinjaItem<'_>,
) -> Result<Option<NinjaPrice>, NinjaPriceError> {
    let ninja = FakeNinja::new(&[("/economy/leagues", LEAGUES), (kind, body)]);
    Folder::new().prices(&ninja).price(game, "Covens", item)
}

fn amount(price: Option<NinjaPrice>) -> Option<(f64, PriceCurrency)> {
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
        change: Some(-13.26),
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
fn a_base_needs_the_same_item_level_and_influences() -> TestResult {
    use NinjaInfluence::{Crusader, Elder, Warlord};
    let base = |item_level, influences: &[NinjaInfluence], corrupted| {
        let item = NinjaItem::Base {
            base_type: "Vaal Regalia",
            item_level,
            influences,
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
fn a_tablet_needs_the_same_rarity() -> TestResult {
    let body = r#"{
        "core": {"primary": "divine", "rates": {"exalted": 400.0}},
        "lines": [
            {"name": "Breach Precursor Tablet", "variant": "Normal", "primaryValue": 0.01,
             "detailsId": "breach-normal"},
            {"name": "Breach Precursor Tablet", "variant": "Rare", "primaryValue": 0.02,
             "detailsId": "breach-rare"}
        ]
    }"#;
    let tablet = |rarity| {
        let item = NinjaItem::Tablet {
            base_type: "Breach Precursor Tablet",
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
    assert_eq!(found.map(|found| found.change), Some(None));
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
