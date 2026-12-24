//! Tests of the calculator on the committed game data.

use pob_build::{CancelToken, WorkProgress};
use pob_core::Game;
use pob_craft::item::{CraftItem, ItemMod, ModKind, Rarity};
use pob_craft::odds::Basis;
use pob_craft::pool::{AffixId, Slot};
use pob_craft::step::Step;
use pob_craft::target::{self, Target};
use pob_data_gen::crafting::mod_id;
use pob_data_gen::game_data::{AffixSource, BaseItemDef};

use super::{
    CalculatorQuery, MethodOdds, Retry, TargetGroup, calculate, combined_methods, target_groups,
};
use crate::crafting::prices::{PriceTable, PriceUnit, UserPrice};
use crate::crafting::tests::{self, TestResult, base, method, shipped};
use crate::crafting::{CraftingGame, EstimateReason};

fn group<'a>(groups: &'a [TargetGroup], text: &str) -> Result<&'a TargetGroup, String> {
    groups
        .iter()
        .find(|group| group.text == text)
        .ok_or_else(|| format!("no group {text}"))
}

/// Sets a price in Chaos Orbs for the item or base `name`.
fn set_price(game: &CraftingGame, prices: &mut PriceTable, name: &str, amount: f64) -> TestResult {
    let item = game.item_names().iter().find(|(_, own)| *own == name);
    let defs = &game.game_data().data.bases;
    let base_id = |def: &BaseItemDef| (def.name == name).then(|| def.base_id.clone())?;
    let id = item
        .map(|(id, _)| id.clone())
        .or_else(|| defs.iter().find_map(base_id));
    let id = &id.ok_or("no item to price")?;
    let unit = PriceUnit::Chaos;
    prices.set_user_price(id, Some(UserPrice { amount, unit }));
    Ok(())
}

fn query(
    game: &CraftingGame,
    item: CraftItem,
    target: Target,
) -> Result<CalculatorQuery, Box<dyn std::error::Error>> {
    let mut prices = PriceTable::default();
    prices.unit = PriceUnit::Chaos;
    if game.game() == Game::Poe1 {
        set_price(game, &mut prices, "Orb of Alteration", 0.1)?;
        set_price(game, &mut prices, "Orb of Transmutation", 0.05)?;
    }
    Ok(CalculatorQuery {
        item,
        target,
        extra: Vec::new(),
        assumptions: game.engine().equal_assumptions(),
        prices,
    })
}

fn rows(game: &CraftingGame, query: &CalculatorQuery) -> Result<Vec<MethodOdds>, &'static str> {
    calculate(game, query, &CancelToken::new(), &WorkProgress::new()).ok_or("canceled")
}

fn row<'a>(rows: &'a [MethodOdds], name: &str) -> Result<&'a MethodOdds, String> {
    let mut rows = rows.iter();
    rows.find(|row| row.name == name)
        .ok_or_else(|| format!("no method {name}"))
}

#[test]
fn sorts_the_methods_by_cost_then_by_chance() -> TestResult {
    let game = shipped(Game::Poe1)?;
    let mut item = CraftItem::new(base(&game, "Vaal Regalia")?, 86);
    item.rarity = Rarity::Magic;
    let groups = target_groups(&game, &item);
    let life = group(&groups, "+# to maximum Life")?;
    assert_eq!(life.slot, Some(Slot::Prefix));
    let levels: Vec<u16> = life.tiers.iter().map(|tier| tier.level).collect();
    assert!(levels.is_sorted_by(|a, b| a >= b));
    let target = Target::all(vec![life.requirement(3)]);
    let query = query(&game, item, target)?;
    let progress = WorkProgress::new();
    let rows = calculate(&game, &query, &CancelToken::new(), &progress).ok_or("canceled")?;
    assert_eq!(progress.percent(), 100);

    let alteration = row(&rows, "Orb of Alteration")?;
    let costs: Vec<f64> = rows.iter().map_while(|row| row.cost).collect();
    assert!(costs.len() > 1 && costs.is_sorted());
    assert_eq!(alteration.retry, Retry::SameItem);
    assert_eq!(alteration.odds.basis, Basis::Exact);
    assert_eq!(alteration.reasons, [EstimateReason::ModCounts]);
    let cost = alteration.cost.ok_or("no cost")?;
    assert!((cost - alteration.attempts * 0.1).abs() < 1e-9);
    assert!(alteration.cost_text.ends_with("Chaos Orbs"));

    let augmentation = row(&rows, "Orb of Augmentation")?;
    assert_eq!(augmentation.retry, Retry::NewItem);
    assert_eq!(
        (augmentation.cost, augmentation.cost_text.as_str()),
        (None, "Unknown")
    );
    // The magic start item is not a plain base.
    assert!(
        augmentation
            .reasons
            .contains(&EstimateReason::StartItemPrice)
    );
    assert_eq!(augmentation.missing_prices, ["Orb of Augmentation"]);
    let unknown: Vec<f64> = rows
        .iter()
        .filter(|row| row.cost.is_none() && !matches!(row.odds.basis, Basis::UpperBound { .. }))
        .map(|row| row.odds.chance)
        .collect();
    assert!(unknown.is_sorted_by(|a, b| a >= b));
    Ok(())
}

/// The implicit modifiers that the method `name` can give `item`.
fn implicits(game: &CraftingGame, item: &CraftItem, name: &str) -> Result<Vec<AffixId>, String> {
    let method = method(game, item, name)?;
    let engine = game.engine();
    let steps = engine.steps(item, &method, &engine.equal_assumptions());
    match steps.map_err(|reason| reason.to_string())?.first() {
        Some(Step::SetImplicit { affixes, .. }) => Ok(affixes.iter().map(|own| own.0).collect()),
        _ => Err(format!("{name} gives no implicit modifier")),
    }
}

#[test]
fn an_ember_replaces_its_last_result() -> TestResult {
    let game = shipped(Game::Poe1)?;
    let item = CraftItem::new(base(&game, "Sorcerer Boots")?, 86);
    let name = "Lesser Eldritch Ember";
    let implicits = implicits(&game, &item, name)?;
    let target = Target::all(vec![target::Requirement(vec![implicits[0]])]);
    let mut query = query(&game, item, target)?;
    set_price(&game, &mut query.prices, name, 1.0)?;
    set_price(&game, &mut query.prices, "Sorcerer Boots", 10.0)?;
    let check = |query: &CalculatorQuery| -> TestResult {
        let rows = rows(&game, query)?;
        let ember = row(&rows, name)?;
        assert_eq!(ember.retry, Retry::SameItem);
        assert!(ember.attempts > 2.0);
        assert_eq!(ember.cost, Some(ember.attempts));
        Ok(())
    };
    check(&query)?;
    // The start item can have another implicit modifier of the same kind.
    query.item.add_implicit(implicits[1]);
    check(&query)
}

#[test]
fn a_vaal_orb_gives_the_chance_inside_one_outcome() -> TestResult {
    for (id, base_name, name) in [
        (Game::Poe1, "Two-Stone Ring", "Vaal Orb: implicit outcome"),
        (Game::Poe2, "Sapphire Ring", "Vaal Orb: enchantment outcome"),
    ] {
        let game = shipped(id)?;
        let item = CraftItem::new(base(&game, base_name)?, 86);
        let implicits = implicits(&game, &item, name)?;
        let target = Target::all(vec![target::Requirement(vec![implicits[0]])]);
        let mut query = query(&game, item, target)?;
        set_price(&game, &mut query.prices, "Vaal Orb", 1.0)?;
        set_price(&game, &mut query.prices, base_name, 1.0)?;
        let rows = rows(&game, &query)?;
        let row = row(&rows, name)?;
        assert!(row.reasons.contains(&EstimateReason::OneOutcome));
        assert!(row.attempts_text.starts_with('>'), "{}", row.attempts_text);
        assert!(row.cost_text.starts_with('>'), "{}", row.cost_text);
    }
    Ok(())
}

#[test]
fn a_copy_of_a_start_item_that_is_not_plain_has_no_price() -> TestResult {
    let game = shipped(Game::Poe1)?;
    let mut item = CraftItem::new(base(&game, "Vaal Regalia")?, 86);
    let groups = target_groups(&game, &item);
    let target = Target::all(vec![group(&groups, "+# to maximum Life")?.requirement(3)]);
    let query_of = |item: &CraftItem| -> Result<_, Box<dyn std::error::Error>> {
        let mut query = query(&game, item.clone(), target.clone())?;
        for name in ["Orb of Alchemy", "Exalted Orb", "Vaal Regalia"] {
            set_price(&game, &mut query.prices, name, 1.0)?;
        }
        Ok(query)
    };
    let plain = rows(&game, &query_of(&item)?)?;
    let alchemy = row(&plain, "Orb of Alchemy")?;
    assert_eq!(alchemy.retry, Retry::NewItem);
    let cost = alchemy.cost.ok_or("no cost")?;
    assert!((cost - (2.0 * alchemy.attempts - 1.0)).abs() < 1e-9);

    item.rarity = Rarity::Rare;
    item.mods.push(ItemMod::Known {
        affix: tests::affix(&game, "Strength6")?,
        slot: Slot::Suffix,
        kind: ModKind::Rolled,
        fractured: false,
    });
    let crafted = rows(&game, &query_of(&item)?)?;
    let exalted = row(&crafted, "Exalted Orb")?;
    assert_eq!(exalted.retry, Retry::NewItem);
    assert_eq!(exalted.cost, None);
    assert_eq!(exalted.missing_prices, [""; 0]);
    assert!(exalted.reasons.contains(&EstimateReason::StartItemPrice));
    Ok(())
}

#[test]
fn a_canceled_calculation_has_no_result() -> TestResult {
    let game = shipped(Game::Poe2)?;
    let item = CraftItem::new(base(&game, "Sapphire Ring")?, 80);
    let query = query(&game, item, Target::default())?;
    let cancel = CancelToken::new();
    cancel.cancel();
    let rows = calculate(&game, &query, &cancel, &WorkProgress::new());
    assert_eq!(rows, None);
    Ok(())
}

#[test]
fn targets_have_the_modifiers_of_every_method() -> TestResult {
    let game = shipped(Game::Poe2)?;
    let item = CraftItem::new(base(&game, "Sapphire Ring")?, 80);
    let engine = game.engine();
    let sources: std::collections::BTreeSet<_> = target_groups(&game, &item)
        .iter()
        .flat_map(|group| &group.tiers)
        .flat_map(|tier| &tier.affixes)
        .map(|&affix| format!("{:?}", engine.affix(affix).source))
        .collect();
    for source in ["Explicit", "Essence", "Desecrated"] {
        assert!(sources.contains(source), "{sources:?}");
    }
    Ok(())
}

#[test]
fn a_tier_of_the_same_level_with_a_higher_value_comes_first() -> TestResult {
    let game = shipped(Game::Poe1)?;
    let item = CraftItem::new(base(&game, "Vaal Regalia")?, 86);
    let groups = target_groups(&game, &item);
    let fire = group(&groups, "+#% to maximum Fire Resistance")?;
    assert_eq!(fire.slot, None);
    let lines: Vec<&str> = fire
        .tiers
        .iter()
        .map(|tier| tier.lines[0].as_str())
        .collect();
    assert_eq!(
        lines,
        [
            "+2% to maximum Fire Resistance",
            "+1% to maximum Fire Resistance"
        ]
    );
    assert_eq!(fire.requirement(0).0, fire.tiers[0].affixes);
    Ok(())
}

#[test]
fn a_target_that_the_base_does_not_roll_has_a_method_that_adds_it() -> TestResult {
    let game = shipped(Game::Poe1)?;
    let item = CraftItem::new(base(&game, "Vaal Regalia")?, 86);
    let class = "Body Armours".to_owned();
    let rules = game.engine().data();
    let outcomes = rules.essences.iter().flat_map(|essence| &essence.outcomes);
    let essence_mods: Vec<&str> = outcomes
        .filter(|outcome| outcome.item_classes.contains(&class))
        .flat_map(|outcome| outcome.mods.iter().map(|(id, _)| id.as_str()))
        .collect();
    let groups = target_groups(&game, &item);
    let affixes = groups
        .iter()
        .filter(|group| group.slot.is_some())
        .filter(|group| group.text.contains("Armour") || group.text.contains("Evasion"))
        .flat_map(|group| &group.tiers)
        .flat_map(|tier| &tier.affixes);
    let mut sources = std::collections::BTreeSet::new();
    for &affix in affixes {
        let def = game.affix_def(affix);
        let allowed = match def.source {
            AffixSource::Master => rules
                .bench
                .iter()
                .any(|option| option.affix_id == def.id && option.item_classes.contains(&class)),
            AffixSource::Veiled => def.weight_keys.iter().any(|key| key == "body_armour"),
            _ => essence_mods.contains(&mod_id(&def.id)),
        };
        assert!(allowed, "no method adds {}", def.id);
        sources.insert(format!("{:?}", def.source));
    }
    let sources: Vec<&str> = sources.iter().map(String::as_str).collect();
    assert_eq!(sources, ["Essence", "Explicit", "Master", "Veiled"]);
    Ok(())
}

#[test]
fn combined_methods_have_two_fossils_or_one_omen() -> TestResult {
    for (id, base_name, name) in [
        (
            Game::Poe1,
            "Vaal Regalia",
            "Metallic Fossil + Pristine Fossil",
        ),
        (
            Game::Poe2,
            "Sapphire Ring",
            "Chaos Orb + Omen of Sinistral Erasure",
        ),
    ] {
        let game = shipped(id)?;
        let item = CraftItem::new(base(&game, base_name)?, 86);
        let methods = combined_methods(&game, &item);
        let names: Vec<_> = methods.iter().map(|own| game.method_name(own)).collect();
        assert!(names.contains(&Some(name.to_owned())), "{names:?}");
        assert!(names.iter().flatten().all(|name| name.contains(" + ")));
    }
    Ok(())
}
