//! Tests of the bench on the committed game data.

use std::sync::Arc;

use pob_core::Game;
use pob_craft::item::{Influence, ModKind, Rarity};
use pob_craft::method::NotUsable;
use pob_craft::pool::{AffixId, Slot};
use pob_data_gen::game_data::AffixSource;

use super::{BenchError, CraftingBench};
use crate::crafting::EstimateReason;
use crate::crafting::tests::{TestResult, affix, base, method, shipped};
use crate::tests::test_state;

const RING: &str = "Rarity: RARE\nDoom Loop\nTwo-Stone Ring\nItem Level: 84\nQuality: 20\n\
                    Implicits: 0\n{fractured}{range:0.5}+(70-79) to maximum Life\n\
                    5% increased Quantity of Gold";

fn bench(game: Game, name: &str) -> Result<CraftingBench, Box<dyn std::error::Error>> {
    let crafting = shipped(game)?;
    let index = base(&crafting, name)?;
    Ok(CraftingBench::from_base(crafting, index, 86, 5)?)
}

fn apply(bench: &mut CraftingBench, name: &str) -> TestResult {
    let method = method(bench.game(), bench.item(), name)?;
    Ok(bench.apply(&method)?)
}

#[test]
fn undo_and_redo_show_the_same_result() -> TestResult {
    let mut bench = bench(Game::Poe1, "Vaal Regalia")?;
    bench.set_item_level(84)?;
    apply(&mut bench, "Orb of Alchemy")?;
    let first = bench.mods();
    assert!(first.len() >= 4);
    assert!(
        first
            .iter()
            .all(|row| row.tier.is_some() && !row.lines.is_empty())
    );
    apply(&mut bench, "Chaos Orb")?;
    let second = bench.mods();
    assert_ne!(first, second);

    bench.undo();
    assert_eq!(bench.mods(), first);
    bench.redo();
    assert_eq!(bench.mods(), second);
    bench.restart();
    assert_eq!(
        (bench.item().item_level, bench.item().rarity),
        (84, Rarity::Normal)
    );
    assert_eq!(bench.used(), []);
    bench.go_to(3);
    assert_eq!(bench.mods(), second);
    assert_eq!(
        bench.game().cost_text(&bench.used()),
        "1x Orb of Alchemy, 1x Chaos Orb"
    );

    let history = bench.history();
    let names: Vec<_> = history.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["Set item level", "Orb of Alchemy", "Chaos Orb"]);
    assert_eq!(history[1].change.added.len(), first.len());
    assert_eq!(history[1].change.notes, ["Rarity: Rare"]);
    assert_ne!(history[2].change.removed, [""; 0]);
    Ok(())
}

#[test]
fn a_new_action_after_an_undo_has_a_new_result() -> TestResult {
    let mut bench = bench(Game::Poe1, "Vaal Regalia")?;
    apply(&mut bench, "Orb of Alchemy")?;
    let first = bench.mods();
    bench.undo();
    apply(&mut bench, "Orb of Alchemy")?;
    assert_ne!(bench.mods(), first);
    assert!(!bench.can_redo());
    assert_eq!(bench.history().len(), 1);
    Ok(())
}

#[test]
fn a_bone_waits_for_the_choice_of_the_player() -> TestResult {
    let mut bench = bench(Game::Poe2, "Sapphire Ring")?;
    apply(&mut bench, "Orb of Alchemy")?;
    let bones = &bench.game().engine().data().bones;
    let names: Vec<String> = bones.iter().map(|bone| bone.name.clone()).collect();
    let used = names.iter().any(|name| apply(&mut bench, name).is_ok());
    assert!(used);
    let choice = bench.choice().ok_or("no choice")?;
    assert_eq!((choice.options.len(), choice.rerolls), (3, 0));
    assert!(apply(&mut bench, "Exalted Orb").is_err());
    assert!(matches!(bench.reroll_choice(), Err(BenchError::NoReroll)));
    assert!(matches!(bench.reveal(3), Err(BenchError::NoChoice)));
    assert!(bench.item_text().is_err());

    bench.reveal(1)?;
    assert_eq!(bench.choice(), None);
    let mods = bench.mods();
    let revealed = mods.last().ok_or("no modifier")?;
    assert_eq!(revealed.affix, Some(choice.options[1].affix));
    assert_eq!(revealed.kind, Some(ModKind::Desecrated));
    bench.undo();
    assert_eq!(bench.choice(), Some(choice));
    Ok(())
}

#[test]
fn a_divine_orb_changes_the_values_that_are_not_fractured() -> TestResult {
    let mut bench = CraftingBench::from_text(shipped(Game::Poe1)?, RING, 3)?;
    assert_eq!(bench.unknown_lines(), ["5% increased Quantity of Gold"]);
    assert_eq!(
        bench.reroll_values_blocked(),
        Some(NotUsable::NothingToChange)
    );
    let strength = affix(bench.game(), "Strength6")?;
    bench.set_mod(None, strength)?;
    bench.set_roll(1, 0, 0.0)?;
    bench.set_roll(1, 0, 2.0)?;
    bench.set_roll(1, 0, 1.0)?;
    assert_eq!(bench.history().len(), 2);
    assert_eq!(bench.mods()[1].rolls, [1.0]);
    let life = bench.mods()[0].clone();
    bench.reroll_values()?;
    assert_eq!(bench.mods()[0], life);
    assert_ne!(bench.mods()[1].rolls, [1.0]);
    assert_eq!(bench.game().cost_text(&bench.used()), "1x Divine Orb");
    Ok(())
}

#[test]
fn edits_keep_the_limits_of_the_item() -> TestResult {
    let mut bench = bench(Game::Poe1, "Vaal Regalia")?;
    let life = affix(bench.game(), "IncreasedLife5")?;
    bench.set_mod(None, life)?;
    assert_eq!(bench.item().rarity, Rarity::Magic);
    let other = affix(bench.game(), "IncreasedLife4")?;
    assert!(matches!(
        bench.set_mod(None, other),
        Err(BenchError::NotUsable(NotUsable::TakenFamily))
    ));
    bench.set_mod(Some(0), other)?;
    assert!(bench.set_rarity(Rarity::Normal).is_err());
    assert!(matches!(bench.remove_mod(1), Err(BenchError::NoModifier)));

    bench.toggle_influence(Influence::Shaper)?;
    bench.toggle_influence(Influence::Elder)?;
    assert!(bench.toggle_influence(Influence::Hunter).is_err());
    bench.toggle_influence(Influence::Elder)?;
    assert_eq!(bench.item().influences, [Influence::Shaper]);

    bench.set_fractured(0, true)?;
    apply(&mut bench, "Regal Orb")?;
    assert!(bench.mods()[0].fractured);
    assert_eq!(bench.mods()[0].kind, Some(ModKind::Rolled));
    let ring = base(bench.game(), "Two-Stone Ring")?;
    bench.set_base(ring)?;
    assert_eq!((bench.item().mods.len(), bench.item().item_level), (0, 86));
    Ok(())
}

#[test]
fn a_modifier_obeys_the_crafted_and_desecrated_limits() -> TestResult {
    let blocked = |result: Result<(), BenchError>| match result {
        Err(BenchError::NotUsable(reason)) => Some(reason),
        _ => None,
    };
    let poe1 = bench(Game::Poe1, "Vaal Regalia")?;
    let master: Vec<AffixId> = poe1
        .game()
        .engine()
        .affixes_of(AffixSource::Master)
        .to_vec();
    let group = |affix: AffixId| {
        let engine = poe1.game().engine();
        engine.group_name(engine.affix(affix).group).to_owned()
    };
    let more = |affix: &AffixId| group(*affix) == "ItemGenerationCanHaveMultipleCraftedMods";
    let more = master.iter().copied().find(more).ok_or("no modifier")?;
    let of_side = |slot| {
        let engine = poe1.game().engine();
        let mut own = master.iter().copied();
        own.find(|&id| engine.affix(id).slot() == Some(slot) && engine.affix(id).level <= 1)
            .ok_or("no bench modifier")
    };
    let (prefix, suffix) = (of_side(Slot::Prefix)?, of_side(Slot::Suffix)?);
    let mut one = poe1.clone();
    one.set_mod(None, prefix)?;
    let second = one.set_mod(None, suffix);
    assert_eq!(blocked(second), Some(NotUsable::TooManyCrafted));
    one.set_mod(Some(0), suffix)?;
    let mut three = poe1.clone();
    three.set_mod(None, more)?;
    three.set_mod(None, prefix)?;
    three.set_mod(None, suffix)?;

    let mut poe2 = bench(Game::Poe2, "Sapphire Ring")?;
    let abyss = |name: &str| affix(poe2.game(), &format!("AbyssModArmourJewellery{name}"));
    let first = abyss("AmanamuSuffixFireChaosResistance")?;
    let second = abyss("KurgalSuffixDexterityAndIntelligence")?;
    poe2.set_mod(None, first)?;
    let result = poe2.set_mod(None, second);
    assert_eq!(blocked(result), Some(NotUsable::TooManyCrafted));
    poe2.set_mod(Some(0), second)?;
    Ok(())
}

#[test]
fn a_removed_influence_takes_its_modifiers_along() -> TestResult {
    let mut bench = CraftingBench::from_text(shipped(Game::Poe1)?, RING, 3)?;
    bench.toggle_influence(Influence::Shaper)?;
    bench.toggle_influence(Influence::Elder)?;
    let game = Arc::clone(bench.game());
    let explicit = game.engine().affixes_of(AffixSource::Explicit);
    let of = |bench: &CraftingBench, tag: &str| {
        let mut own = explicit.iter().copied();
        own.find(|&id| {
            let def = game.affix_def(id);
            def.level <= 80
                && def.weight_keys.iter().any(|key| key == tag)
                && game.engine().fits(bench.item(), id)
        })
        .ok_or_else(|| format!("no modifier for {tag}"))
    };
    for tag in ["ring_shaper", "ring_elder"] {
        let affix = of(&bench, tag)?;
        bench.set_mod(None, affix)?;
    }
    let before = bench.mods();
    let rows = bench.history().len();
    bench.toggle_influence(Influence::Shaper)?;
    assert_eq!(bench.mods(), [before[0].clone(), before[2].clone()]);
    assert_eq!(bench.history().len(), rows + 1);
    let change = &bench.history()[rows].change;
    assert_eq!(change.removed.len(), 1);
    assert_eq!(change.notes, ["-Shaper Item"]);
    let text = bench.item_text()?;
    assert!(
        !text.contains("Shaper Item") && text.contains("Elder Item"),
        "{text}"
    );
    bench.undo();
    assert_eq!(bench.mods(), before);
    Ok(())
}

#[test]
fn an_eldritch_item_cannot_get_an_influence() -> TestResult {
    let mut bench = bench(Game::Poe1, "Sorcerer Boots")?;
    assert!(bench.takes_influence(Influence::Shaper));
    apply(&mut bench, "Lesser Eldritch Ember")?;
    assert!(!bench.takes_influence(Influence::Shaper));
    assert!(matches!(
        bench.toggle_influence(Influence::Shaper),
        Err(BenchError::NotUsable(NotUsable::EldritchImplicit))
    ));
    Ok(())
}

#[test]
fn a_replaced_item_leaves_the_slot_that_refuses_its_new_base() -> TestResult {
    let crafting = shipped(Game::Poe1)?;
    let session = test_state();
    session.new_build(Game::Poe1)?;
    session.add_item(RING)?;
    session.lock()?.equip_pool_item(1, "Ring 1")?;
    let equipped = || -> Result<bool, Box<dyn std::error::Error>> {
        let state = session.lock()?;
        let doc = state.active_build().ok_or("no build")?;
        let mut slots = doc.item_sets.iter().flat_map(|set| &set.slots);
        Ok(slots.any(|slot| slot.item_id == 1))
    };
    let mut bench = session.craft_build_item(&crafting, 1, 9)?;
    session.replace_crafted_item(&bench)?;
    assert!(equipped()?);
    bench.set_base(base(&crafting, "Cobalt Jewel")?)?;
    session.replace_crafted_item(&bench)?;
    assert!(!equipped()?);
    session.lock()?.undo()?;
    assert!(equipped()?);
    Ok(())
}

#[test]
fn a_build_item_goes_to_the_bench_and_back_as_one_undo_step() -> TestResult {
    let crafting = shipped(Game::Poe1)?;
    let session = test_state();
    session.new_build(Game::Poe1)?;
    session.add_item(RING)?;
    let texts = || -> Result<Vec<String>, Box<dyn std::error::Error>> {
        let state = session.lock()?;
        let doc = state.active_build().ok_or("no build")?;
        Ok(doc.items.iter().map(|item| item.text.clone()).collect())
    };
    let old = texts()?;
    let mut bench = session.craft_build_item(&crafting, 1, 9)?;
    apply(&mut bench, "Chaos Orb")?;
    session.replace_crafted_item(&bench)?;
    let new = texts()?;
    assert_eq!(new.len(), 1);
    for kept in [
        "Doom Loop",
        "Quality: 20",
        "Quantity of Gold",
        "{fractured}",
    ] {
        assert!(new[0].contains(kept), "{}", new[0]);
    }
    let read = CraftingBench::from_text(Arc::clone(&crafting), &new[0], 1)?;
    assert_eq!(read.mods().len(), bench.mods().len());
    session.lock()?.undo()?;
    assert_eq!(texts()?, old);

    session.add_crafted_item(&bench)?;
    assert_eq!(texts()?.len(), 2);
    assert!(session.craft_build_item(&crafting, 9, 9).is_err());
    assert!(
        session
            .craft_build_item(&shipped(Game::Poe2)?, 1, 9)
            .is_err()
    );
    session.new_build(Game::Poe1)?;
    assert!(session.replace_crafted_item(&bench).is_err());
    Ok(())
}

#[test]
fn chosen_omens_join_the_methods_that_they_can_change() -> TestResult {
    let mut bench = bench(Game::Poe2, "Sapphire Ring")?;
    let omens = bench.game().engine().data().omens.iter();
    let whittling = omens
        .filter(|omen| omen.name == "Omen of Whittling")
        .map(|omen| omen.base_id.clone())
        .collect::<Vec<_>>();
    assert_eq!(whittling.len(), 1);
    apply(&mut bench, "Orb of Alchemy")?;

    let rows = bench.methods(&whittling);
    let row = |name: &str| {
        let found = rows.iter().find(|row| row.name == name);
        found.ok_or_else(|| format!("no method {name}"))
    };
    let chaos = row("Chaos Orb")?;
    assert_eq!(
        bench.game().cost_text(&chaos.cost),
        "1x Chaos Orb, 1x Omen of Whittling"
    );
    assert_eq!(chaos.info.blocked, None);
    assert_eq!(chaos.reasons, [EstimateReason::Weights]);
    let alchemy = row("Orb of Alchemy")?;
    assert_eq!(alchemy.cost.len(), 1);
    assert_eq!(alchemy.info.blocked, Some(NotUsable::Rarity));
    assert_eq!(alchemy.reasons, []);
    Ok(())
}

#[test]
fn a_build_item_keeps_its_exact_values() -> TestResult {
    let bows = [
        (Game::Poe1, "Thicket Bow", "Adds 35 to 75 Fire Damage"),
        (Game::Poe2, "Crude Bow", "Adds 35 to 70 Fire Damage"),
    ];
    for (game, bow, damage) in bows {
        let crafting = shipped(game)?;
        let text =
            format!("Rarity: RARE\nDoom Horn\n{bow}\nItem Level: 84\nImplicits: 0\n{damage}");
        let mut bench = CraftingBench::from_text(crafting, &text, 1)?;
        assert_eq!(bench.unknown_lines(), [""; 0]);
        assert_eq!(bench.mods()[0].lines, [damage]);
        assert_eq!(bench.mods()[0].rolls.len(), 2);
        assert!(bench.item_text()?.ends_with(damage));

        let first = bench.mods()[0].rolls[0];
        bench.set_roll(0, 1, 1.0)?;
        let row = &bench.mods()[0];
        assert_eq!(row.rolls, [first, 1.0]);
        assert!(row.lines[0].starts_with("Adds 35 to "), "{:?}", row.lines);
        assert_ne!(row.lines, [damage]);
        let changed = bench.item_text()?;
        assert!(changed.contains(&row.lines[0]), "{changed}");
    }
    Ok(())
}

#[test]
fn an_item_with_too_many_modifiers_is_over_its_limit() -> TestResult {
    let resistances =
        ["Fire", "Cold", "Lightning"].map(|name| format!("+40% to {name} Resistance"));
    let text = |more: &str| {
        format!(
            "Rarity: RARE\nDoom Loop\nTwo-Stone Ring\nItem Level: 84\nImplicits: 0\n{}{more}",
            resistances.join("\n")
        )
    };
    let game = shipped(Game::Poe1)?;
    let bench = CraftingBench::from_text(Arc::clone(&game), &text(""), 1)?;
    assert_eq!(bench.unknown_lines(), [""; 0]);
    assert_eq!(bench.item().count(Slot::Suffix), 3);
    assert!(!bench.is_over_limit());
    let bench = CraftingBench::from_text(game, &text("\n+30 to Dexterity"), 1)?;
    assert_eq!(bench.item().count(Slot::Suffix), 4);
    assert!(bench.is_over_limit());
    Ok(())
}
