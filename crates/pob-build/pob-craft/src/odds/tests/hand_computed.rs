//! Chances of small pools. Each expected value is the arithmetic of the weights.

use pob_data_gen::game_data::AffixType::{Corrupted, Prefix, Suffix};

use super::fixtures::{
    RUN, TestResult, add, affix, all_of, assert_near, exact, explicit, four_prefixes, game, rare,
    reforge, rolled,
};
use crate::item::{CraftItem, Influence, ItemMod, ModKind, Rarity};
use crate::odds::{Basis, Odds};
use crate::pool::{AffixId, PoolRule, Slot};
use crate::step::{CountChances, ModFilter, Step};
use crate::target::Target;

#[test]
fn a_second_pick_uses_the_weights_that_are_left() -> TestResult {
    // Two tiers of Life, Mana, and two suffixes.
    let game = game(&[
        affix(Prefix, "Life", 100),
        affix(Prefix, "Life", 300),
        affix(Prefix, "Mana", 600),
        affix(Suffix, "Cold", 500),
        affix(Suffix, "Fire", 500),
    ])?;
    let magic = CraftItem {
        rarity: Rarity::Magic,
        ..CraftItem::new(0, 86)
    };
    let top_life = all_of(&[&[1]]);
    assert_near(exact(&game, &magic, &[add(1)], &top_life)?, 300.0 / 2000.0);
    // The other side leaves the prefixes, so Life rolls first or after a suffix.
    let two = 300.0 / 2000.0 + 1000.0 / 2000.0 * (300.0 / 1000.0);
    assert_near(exact(&game, &magic, &[add(2)], &top_life)?, two);
    // On a rare item the second pick can be on the same side, but not of the same family.
    let after_mana = 600.0 / 2000.0 * (300.0 / 1400.0);
    let after_suffix = 1000.0 / 2000.0 * (300.0 / 1500.0);
    let two = 300.0 / 2000.0 + after_mana + after_suffix;
    assert_near(exact(&game, &rare(vec![]), &[add(2)], &top_life)?, two);
    // Both orders of two wanted modifiers.
    let both = all_of(&[&[0, 1], &[3]]);
    let two = 400.0 / 2000.0 * (500.0 / 1600.0) + 500.0 / 2000.0 * (400.0 / 1500.0);
    assert_near(exact(&game, &rare(vec![]), &[add(2)], &both)?, two);
    Ok(())
}

#[test]
fn counts_follow_their_chances_and_keep_present_modifiers() -> TestResult {
    let game = four_prefixes()?;
    let steps = reforge(Rarity::Rare, CountChances(vec![(1, 3), (2, 1)]), explicit());
    // One of 4 prefixes, or two of 4.
    let chance = 3.0 / 4.0 * (1.0 / 4.0) + 1.0 / 4.0 * (2.0 / 4.0);
    let item = rare(vec![rolled(3, Slot::Prefix)]);
    assert_near(exact(&game, &item, &steps, &all_of(&[&[0]]))?, chance);
    // Without the removal, the item has one of the modifiers already.
    let chance = 1.0 / 4.0 * (1.0 / 3.0);
    assert_near(exact(&game, &item, &steps[1..], &all_of(&[&[0]]))?, chance);
    // The fourth prefix has no slot.
    assert_near(exact(&game, &item, &[add(4)], &all_of(&[&[0]]))?, 2.0 / 3.0);
    Ok(())
}

#[test]
fn a_part_of_the_requirements_and_blocked_modifiers() -> TestResult {
    let game = four_prefixes()?;
    let one_of_two = Target {
        min_required: 1,
        ..all_of(&[&[0], &[1]])
    };
    // Not both picks from C and D.
    let any = 1.0 - 2.0 / 4.0 * (1.0 / 3.0);
    assert_near(exact(&game, &rare(vec![]), &[add(2)], &one_of_two)?, any);
    let without_c = Target {
        blocked: vec![AffixId(2)],
        ..one_of_two
    };
    // Of the 6 pairs, AB, AD, and BD remain.
    assert_near(
        exact(&game, &rare(vec![]), &[add(2)], &without_c)?,
        3.0 / 6.0,
    );
    Ok(())
}

#[test]
fn tag_percents_multiply_and_a_rule_can_need_a_tag() -> TestResult {
    let tagged = |family: &str, weight, tags: &[&str]| {
        let mut own = affix(Prefix, family, weight);
        own.tags = tags.iter().map(|&tag| tag.to_owned()).collect();
        own
    };
    let game = game(&[
        tagged("A", 100, &["fire", "attack"]),
        tagged("B", 100, &["fire"]),
        tagged("C", 100, &[]),
    ])?;
    let tag = |name: &str| game.tag(name).ok_or("unknown tag");
    let scaled = PoolRule {
        tag_percent: vec![(tag("fire")?, 200), (tag("attack")?, 1000)],
        ..explicit()
    };
    let one = |rule| reforge(Rarity::Rare, CountChances::exactly(1), rule);
    let item = CraftItem::new(0, 86);
    let total = 100.0 * 2.0 * 10.0 + 100.0 * 2.0 + 100.0;
    assert_near(
        exact(&game, &item, &one(scaled), &all_of(&[&[0]]))?,
        2000.0 / total,
    );
    let only_fire = PoolRule {
        with_any_tag: vec![tag("fire")?],
        ..explicit()
    };
    assert_near(
        exact(&game, &item, &one(only_fire), &all_of(&[&[1]]))?,
        1.0 / 2.0,
    );
    Ok(())
}

#[test]
fn a_modifier_with_two_families_excludes_both() -> TestResult {
    let mut hybrid = affix(Prefix, "A", 1);
    hybrid.families.push("B".to_owned());
    let game = game(&[
        hybrid,
        affix(Prefix, "A", 1),
        affix(Prefix, "B", 1),
        affix(Prefix, "C", 1),
    ])?;
    // The hybrid leaves only C. A leaves B and C, B leaves A and C, C leaves all three.
    let single_and_c = 1.0 / 4.0 * (1.0 / 2.0);
    let c_then_a = 1.0 / 4.0 * (1.0 / 3.0);
    let a_and_c = all_of(&[&[1], &[3]]);
    assert_near(
        exact(&game, &rare(vec![]), &[add(2)], &a_and_c)?,
        single_and_c + c_then_a,
    );
    let hybrid_and_c = all_of(&[&[0], &[3]]);
    assert_near(
        exact(&game, &rare(vec![]), &[add(2)], &hybrid_and_c)?,
        1.0 / 4.0 + c_then_a,
    );
    Ok(())
}

#[test]
fn a_tag_of_a_modifier_changes_the_next_weights() -> TestResult {
    let mut attack = affix(Prefix, "Attack", 1);
    attack.adds = vec!["has_attack".to_owned()];
    let mut caster = affix(Prefix, "Caster", 1);
    caster.weights = vec![("has_attack".to_owned(), 0), ("default".to_owned(), 1)];
    let game = game(&[attack, caster, affix(Prefix, "Life", 1)])?;
    // Life and then Caster, or Caster first. After Attack, Caster cannot roll.
    let chance = 1.0 / 3.0 + 1.0 / 3.0 * (1.0 / 2.0);
    let caster = all_of(&[&[1]]);
    assert_near(exact(&game, &rare(vec![]), &[add(2)], &caster)?, chance);
    // A removal takes the tag away.
    let item = rare(vec![rolled(0, Slot::Prefix)]);
    let clear = Step::Clear(ModFilter::default());
    assert_near(exact(&game, &item, &[add(2)], &caster)?, 0.0);
    assert_near(exact(&game, &item, &[clear, add(1)], &caster)?, 1.0 / 3.0);
    Ok(())
}

#[test]
fn removals_and_fractures_have_equal_chances() -> TestResult {
    let mut low = affix(Suffix, "C", 1);
    low.level = 1;
    let mut high = affix(Suffix, "D", 1);
    high.level = 50;
    let game = game(&[affix(Prefix, "A", 1), affix(Prefix, "B", 1), low, high])?;
    let item = rare(vec![
        rolled(0, Slot::Prefix),
        rolled(1, Slot::Prefix),
        rolled(3, Slot::Suffix),
    ]);
    let remove = |count, lowest_level| Step::Remove {
        count,
        filter: ModFilter::default(),
        lowest_level,
    };
    let keeps_a = all_of(&[&[0]]);
    assert_near(
        exact(&game, &item, &[remove(1, false)], &keeps_a)?,
        2.0 / 3.0,
    );
    assert_near(
        exact(&game, &item, &[remove(2, false)], &keeps_a)?,
        1.0 / 3.0,
    );
    // Only the two prefixes have the lowest level.
    assert_near(
        exact(&game, &item, &[remove(1, true)], &keeps_a)?,
        1.0 / 2.0,
    );
    let lock_and_clear = [
        Step::Fracture(ModFilter::default()),
        Step::Clear(ModFilter::default()),
    ];
    assert_near(exact(&game, &item, &lock_and_clear, &keeps_a)?, 1.0 / 3.0);
    Ok(())
}

#[test]
fn lists_replacements_influences_and_implicits() -> TestResult {
    let mut shaper = affix(Suffix, "Shaper", 1);
    shaper.weights = vec![("ring_shaper".to_owned(), 300)];
    let game = game(&[
        affix(Prefix, "A", 100),
        affix(Prefix, "A", 0),
        affix(Prefix, "B", 0),
        shaper,
        affix(Corrupted, "I", 0),
        affix(Corrupted, "J", 0),
    ])?;
    let item = rare(vec![rolled(0, Slot::Prefix)]);
    // A is on the item, so the list has only B.
    let list = Step::AddOneOf {
        affixes: vec![(AffixId(1), 5), (AffixId(2), 1)],
        kind: ModKind::Crafted,
        fractured: false,
    };
    assert_near(exact(&game, &item, &[list], &all_of(&[&[2]]))?, 1.0);
    let replace = Step::ReplaceOneOf(vec![(AffixId(0), AffixId(1)), (AffixId(0), AffixId(2))]);
    assert_near(exact(&game, &item, &[replace], &all_of(&[&[2]]))?, 0.5);
    let maybe = Step::Chance {
        percent: 40,
        steps: vec![Step::AddInfluence(Influence::Shaper)],
    };
    // With the influence, the suffix has 300 of the 400.
    assert_near(
        exact(&game, &rare(vec![]), &[maybe, add(1)], &all_of(&[&[3]]))?,
        0.4 * (300.0 / 400.0),
    );
    let implicit = Step::SetImplicit {
        removes: vec![AffixId(4)],
        affixes: vec![(AffixId(4), 1), (AffixId(5), 3)],
    };
    let twice = [implicit.clone(), implicit];
    // The second one replaces only the first implicit modifier.
    let chance = 3.0 / 4.0 + 1.0 / 4.0 * (3.0 / 4.0);
    assert_near(exact(&game, &item, &twice, &all_of(&[&[5]]))?, chance);
    Ok(())
}

#[test]
fn a_blocked_implicit_modifier_is_no_success() -> TestResult {
    let game = game(&[affix(Corrupted, "I", 0), affix(Corrupted, "J", 0)])?;
    let corrupt = Step::SetImplicit {
        removes: Vec::new(),
        affixes: vec![(AffixId(0), 10), (AffixId(1), 90)],
    };
    let target = Target {
        blocked: vec![AffixId(0)],
        ..all_of(&[])
    };
    let chance = exact(&game, &rare(vec![]), &[corrupt], &target)?;
    assert_near(chance, 90.0 / 100.0);
    // The item has it before the steps.
    let mut item = rare(vec![]);
    item.implicits.push(AffixId(0));
    assert!(!target.met(&item));
    assert_near(exact(&game, &item, &[], &target)?, 0.0);
    Ok(())
}

#[test]
fn the_list_has_each_modifier_with_its_share() -> TestResult {
    let game = game(&[
        affix(Prefix, "Life", 100),
        affix(Prefix, "Life", 300),
        affix(Prefix, "Mana", 400),
        affix(Prefix, "Fire", 0),
    ])?;
    let magic = CraftItem {
        rarity: Rarity::Magic,
        ..CraftItem::new(0, 86)
    };
    let one = game
        .chance_by_affix(&magic, &[add(1)], &RUN)
        .ok_or("cancelled")?;
    let ids: Vec<u32> = one.iter().map(|(affix, _)| affix.0).collect();
    assert_eq!(ids, [0, 1, 2]);
    for ((_, odds), weight) in one.iter().zip([100.0, 300.0, 400.0]) {
        assert_near(odds.chance, weight / 800.0);
        assert_eq!(odds.basis, Basis::Exact);
    }
    // The present modifier stays, and only a suffix or another family follows.
    let item = rare(vec![rolled(0, Slot::Prefix)]);
    let next = game
        .chance_by_affix(&item, &[add(1)], &RUN)
        .ok_or("cancelled")?;
    assert_eq!(
        next,
        [
            (AffixId(0), Odds::exact(1.0)),
            (AffixId(2), Odds::exact(1.0))
        ]
    );
    let hidden = rare(vec![ItemMod::Unrevealed { slot: Slot::Prefix }]);
    assert_eq!(game.chance_by_affix(&hidden, &[], &RUN), Some(Vec::new()));
    Ok(())
}

#[test]
fn a_modifier_that_allows_another_prefix_opens_a_slot() -> TestResult {
    let mut more = affix(Suffix, "More", 100);
    more.lines = vec!["+1 Prefix Modifier allowed".to_owned()];
    let game = game(&[
        affix(Prefix, "A", 1),
        affix(Prefix, "B", 1),
        affix(Prefix, "C", 1),
        affix(Prefix, "D", 200),
        more,
        affix(Suffix, "E", 300),
    ])?;
    let full = rare((0..3).map(|at| rolled(at, Slot::Prefix)).collect());
    // The suffix comes first, because the prefixes are full. Then D and E are left.
    let expected = 100.0 / 400.0 * (200.0 / 500.0);
    let target = all_of(&[&[3]]);
    assert_near(exact(&game, &full, &[add(2)], &target)?, expected);
    Ok(())
}
