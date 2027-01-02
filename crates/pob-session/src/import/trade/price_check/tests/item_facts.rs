//! Tests for item facts: catalyst quality, unrevealed mods, stored experience, decimal weapon
//! properties, and `PoE` 2 sockets.

use std::collections::BTreeSet;

use pob_build::trade::TradeData;
use pob_core::Game;
use pob_fixtures::{shipped_bundle, workspace_data_dir};
use serde_json::{Value, json};

use super::super::{PriceBound, PriceCheck, facts};
use super::{TestResult, check, check_text, summary};

fn find_filter<'a>(check: &'a PriceCheck, text: &str) -> Option<&'a super::super::PriceFilter> {
    check.filters.iter().find(|filter| filter.text == text)
}

#[test]
fn catalyst_items_without_quality_filter_out_catalysed_matches() -> TestResult {
    for (game, class, base, group) in [
        (Game::Poe1, "Amulets", "Amber Amulet", "misc_filters"),
        (Game::Poe1, "Belts", "Leather Belt", "misc_filters"),
        (Game::Poe1, "Rings", "Ruby Ring", "misc_filters"),
        (Game::Poe2, "Amulets", "Gold Amulet", "type_filters"),
        (Game::Poe2, "Jewels", "Diamond", "type_filters"),
        (Game::Poe2, "Rings", "Ruby Ring", "type_filters"),
    ] {
        let text = format!(
            "Item Class: {class}\nRarity: Rare\nGale Loop\n{base}\n--------\nItem Level: 80\n\
             --------\n+50 to maximum Life"
        );
        let mut found = check_text(game, &text)?;
        let filter = find_filter(&found, "No quality").ok_or("no filter")?;
        assert!(filter.on && filter.is_fact && filter.has_effect());
        assert_eq!(
            (filter.bound, filter.min, filter.max),
            (PriceBound::Fixed, None, Some(0.0))
        );
        let query = found.query();
        assert_eq!(
            query["filters"][group]["filters"]["quality"],
            json!({ "max": 0 }),
            "{game} {class}"
        );
        if let Some(filter) = found.filters.iter_mut().find(|f| f.text == "No quality") {
            filter.on = false;
        }
        assert_eq!(
            found.query()["filters"][group]["filters"]["quality"],
            Value::Null
        );
    }
    for (game, class, base, title, group) in [
        (
            Game::Poe1,
            "Rings",
            "Prismatic Ring",
            "The Taming",
            "misc_filters",
        ),
        (
            Game::Poe2,
            "Rings",
            "Sapphire Ring",
            "Dream Fragments",
            "type_filters",
        ),
    ] {
        let text = format!(
            "Item Class: {class}\nRarity: Unique\n{title}\n{base}\n--------\nItem Level: 80\n\
             --------\n+20% to all Elemental Resistances"
        );
        let found = check_text(game, &text)?;
        let filter = find_filter(&found, "No quality").ok_or("no filter")?;
        assert!(filter.on && filter.is_fact);
        assert_eq!(
            found.query()["filters"][group]["filters"]["quality"],
            json!({ "max": 0 }),
            "{game} {title}"
        );
    }
    Ok(())
}

#[test]
fn items_with_quality_or_outside_catalyst_classes_have_no_quality_filter() -> TestResult {
    let item = |class: &str, rarity: &str, names: &str, extra: &str| {
        format!(
            "Item Class: {class}\nRarity: {rarity}\n{names}\n--------\n{extra}\
             Item Level: 80\n--------\n+50 to maximum Life"
        )
    };
    for (game, text) in [
        (
            Game::Poe1,
            item(
                "Rings",
                "Rare",
                "Gale Loop\nRuby Ring",
                "Quality (Life and Mana Modifiers): +20% (augmented)\n--------\n",
            ),
        ),
        (
            Game::Poe1,
            item(
                "Rings",
                "Rare",
                "Gale Loop\nRuby Ring",
                "Quality: +20% (augmented)\n--------\n",
            ),
        ),
        (
            Game::Poe1,
            item("Jewels", "Rare", "Gale Shard\nCobalt Jewel", ""),
        ),
        (
            Game::Poe2,
            item("Belts", "Rare", "Gale Strap\nUtility Belt", ""),
        ),
        (Game::Poe1, item("Rings", "Normal", "Ruby Ring", "")),
        (
            Game::Poe1,
            "Item Class: Rings\nRarity: Unique\nThe Taming\nPrismatic Ring\n--------\n\
             Item Level: 80\n--------\nUnidentified"
                .to_owned(),
        ),
        (
            Game::Poe1,
            "Item Class: Rings\nRarity: Rare\nGale Loop\nRuby Ring\n--------\n\
             Item Level: 80\n--------\n+50 to maximum Life\n--------\nCorrupted"
                .to_owned(),
        ),
        (
            Game::Poe2,
            "Item Class: Rings\nRarity: Rare\nGale Loop\nRuby Ring\n--------\n\
             Item Level: 80\n--------\n+50 to maximum Life\n--------\nSanctified"
                .to_owned(),
        ),
    ] {
        let found = check_text(game, &text)?;
        assert_eq!(find_filter(&found, "No quality"), None, "{game} {text}");
    }
    Ok(())
}

#[test]
fn poe2_catalyst_classes_match_the_shipped_game_data() -> TestResult {
    let data = shipped_bundle(Game::Poe2)?;
    let classes: BTreeSet<&str> = data
        .catalysts
        .iter()
        .flat_map(|catalyst| catalyst.item_classes.iter().map(String::as_str))
        .collect();
    let expected: BTreeSet<&str> = facts::POE2_CATALYST_CLASSES.into_iter().collect();
    assert_eq!(classes, expected);
    Ok(())
}

#[test]
fn poe2_counts_unrevealed_mods_with_a_pseudo_stat() -> TestResult {
    let trade = TradeData::load_from_dir(Game::Poe2, &workspace_data_dir())?;
    assert!(
        trade
            .pseudo_stats
            .iter()
            .any(|stat| stat.id == facts::UNREVEALED_MODS)
    );
    let jewel = check(Game::Poe2, "unique_unrevealed")?;
    let filter = find_filter(&jewel, "Unrevealed mods").ok_or("no filter")?;
    assert!(filter.on && filter.is_fact);
    assert_eq!(
        (filter.bound, filter.min, filter.max),
        (PriceBound::Min, Some(4.0), None)
    );
    let query = jewel.query();
    assert_eq!(
        query["filters"]["misc_filters"]["filters"]["veiled"],
        Value::Null
    );
    assert_eq!(
        query["stats"],
        json!([{
            "type": "and",
            "filters": [{ "id": facts::UNREVEALED_MODS, "value": { "min": 4 } }],
        }])
    );
    Ok(())
}

#[test]
fn stored_experience_shows_millions_and_sends_the_full_integer() -> TestResult {
    let lens = check(Game::Poe1, "facetors_lens")?;
    let filter = find_filter(&lens, "Stored experience (millions)").ok_or("no filter")?;
    // A stat has a wider field than a fact, and a slider.
    assert!(filter.on && !filter.is_fact && filter.has_effect());
    assert_eq!(filter.min, Some(350.0));
    assert_eq!(
        lens.query()["filters"]["misc_filters"]["filters"]["stored_experience"],
        json!({ "min": 350_000_000 })
    );

    for (raw, shown, sent) in [
        ("350,000,000", 350.0, 350_000_000_i64),
        ("12,500,000", 12.5, 12_500_000),
        ("123 456 789", 123.0, 123_000_000),
        ("290,000", 0.29, 290_000),
    ] {
        let text = format!(
            "Item Class: Stackable Currency\nRarity: Currency\nFacetor's Lens\n--------\n\
             Stored Experience: {raw}\n--------\nAdds stored experience to a gem"
        );
        let mut found = check_text(Game::Poe1, &text)?;
        let filter = find_filter(&found, "Stored experience (millions)").ok_or("no filter")?;
        assert_eq!(filter.min, Some(shown), "{raw}");
        assert_eq!(
            found.query()["filters"]["misc_filters"]["filters"]["stored_experience"],
            json!({ "min": sent }),
            "{raw}"
        );
        if let Some(filter) = found.filters.first_mut() {
            filter.min = None;
            assert!(!filter.has_effect());
        }
        assert_eq!(
            found.query()["filters"]["misc_filters"]["filters"]["stored_experience"],
            Value::Null
        );
    }
    Ok(())
}

#[test]
fn decimal_weapon_properties_keep_two_decimals_from_ten() -> TestResult {
    let mut talisman = check(Game::Poe2, "magic_talisman")?;
    let crit = find_filter(&talisman, "Critical hit chance").ok_or("no crit")?;
    assert_eq!(crit.min, Some(15.95));
    let slider = crit.slider.ok_or("no slider")?;
    assert_eq!((slider.min, slider.max, slider.step), (7.98, 15.95, 0.01));
    for filter in &mut talisman.filters {
        filter.on = filter.text == "Critical hit chance";
    }
    assert_eq!(
        talisman.query()["filters"]["equipment_filters"]["filters"]["crit"],
        json!({ "min": 15.95 })
    );

    let crossbow = "Item Class: Crossbows\nRarity: Rare\nGale Bolt\nSiege Crossbow\n--------\n\
        Physical Damage: 50-100\nCritical Hit Chance: 12.34%\nAttacks per Second: 10.25\n\
        Reload Time: 10.55\n--------\nItem Level: 80\n--------\n+100 to Accuracy Rating";
    let found = check_text(Game::Poe2, crossbow)?;
    let aps = find_filter(&found, "Attacks per second").ok_or("no aps")?;
    assert_eq!(aps.min, Some(10.25));
    assert_eq!(
        aps.slider.map(|s| (s.min, s.max, s.step)),
        Some((5.13, 10.25, 0.01))
    );
    let reload = find_filter(&found, "Reload time").ok_or("no reload")?;
    assert_eq!(reload.max, Some(10.55));
    assert_eq!(
        reload.slider.map(|s| (s.min, s.max, s.step)),
        Some((10.55, 15.82, 0.01))
    );
    Ok(())
}

#[test]
fn poe2_sockets_use_total_augment_sockets() -> TestResult {
    let mut gloves = check(Game::Poe2, "rare_gloves")?;
    let sockets = find_filter(&gloves, "Sockets").ok_or("no sockets")?;
    assert!(!sockets.on && sockets.is_fact);
    assert_eq!(sockets.min, Some(2.0));
    let shown = summary(&gloves)["filters"].to_string();
    assert!(shown.contains("[ ] Sockets | min 2 | fact"), "{shown}");
    for filter in &mut gloves.filters {
        filter.on = filter.text == "Sockets";
    }
    let equipment = &gloves.query()["filters"]["equipment_filters"]["filters"];
    assert_eq!(equipment["total_augment_sockets"], json!({ "min": 2 }));
    assert_eq!(equipment["rune_sockets"], Value::Null);
    Ok(())
}
