//! Unrevealed modifiers and the choice of a reveal.

use pob_data_gen::game_data::AffixType::{Prefix, Suffix};

use super::fixtures::{
    TestResult, affix, all_of, assert_near, exact, explicit, game, rare, rolled,
};
use crate::item::ModKind;
use crate::pool::{AffixId, Slot};
use crate::step::{CountChances, RollCount, Step};
use crate::target::Target;

fn show(options: u8) -> Step {
    Step::Reveal {
        options,
        guaranteed: Vec::new(),
        rerolls: 0,
        rule: explicit(),
        kind: ModKind::Desecrated,
    }
}

const HIDE: Step = Step::AddUnrevealed {
    count: RollCount::Add(1),
    slot: Some(Slot::Prefix),
};

#[test]
fn the_player_takes_a_wanted_modifier() -> TestResult {
    let game = game(&[
        affix(Prefix, "A", 100),
        affix(Prefix, "B", 200),
        affix(Prefix, "C", 300),
        affix(Suffix, "D", 400),
    ])?;
    let wants_a = all_of(&[&[0]]);
    // The reveal shows A first, or after B or C.
    let two = 100.0 / 600.0 + 200.0 / 600.0 * (100.0 / 400.0) + 300.0 / 600.0 * (100.0 / 300.0);
    assert_near(
        exact(&game, &rare(vec![]), &[HIDE, show(2)], &wants_a)?,
        two,
    );
    assert_near(
        exact(&game, &rare(vec![]), &[HIDE, show(3)], &wants_a)?,
        1.0,
    );
    // B is on the item, so the reveal can show only A and C.
    let item = rare(vec![rolled(1, Slot::Prefix)]);
    assert_near(
        exact(&game, &item, &[HIDE, show(1)], &wants_a)?,
        100.0 / 400.0,
    );
    Ok(())
}

#[test]
fn the_player_avoids_a_blocked_modifier() -> TestResult {
    let game = game(&[
        affix(Prefix, "A", 1),
        affix(Prefix, "B", 1),
        affix(Prefix, "C", 1),
    ])?;
    let not_a_or_b = Target {
        blocked: vec![AffixId(0), AffixId(1)],
        ..all_of(&[])
    };
    // It fails only when the reveal shows A and B, in one of the two orders.
    assert_near(
        exact(&game, &rare(vec![]), &[HIDE, show(2)], &not_a_or_b)?,
        1.0 - 2.0 / 3.0 * (1.0 / 2.0),
    );
    Ok(())
}

#[test]
fn a_hidden_modifier_takes_an_open_side() -> TestResult {
    let game = game(&[affix(Prefix, "A", 1), affix(Suffix, "B", 1)])?;
    let hide = Step::AddUnrevealed {
        count: RollCount::Add(1),
        slot: None,
    };
    let steps = [hide, show(1)];
    assert_near(
        exact(&game, &rare(vec![]), &steps, &all_of(&[&[1]]))?,
        1.0 / 2.0,
    );
    Ok(())
}

#[test]
fn a_second_look_gives_another_chance() -> TestResult {
    let game = game(&[
        affix(Prefix, "A", 1),
        affix(Prefix, "B", 2),
        affix(Prefix, "C", 3),
    ])?;
    let Step::Reveal { rule, kind, .. } = show(1) else {
        return Err("not a reveal".into());
    };
    let twice = Step::Reveal {
        options: 1,
        guaranteed: Vec::new(),
        rerolls: 1,
        rule,
        kind,
    };
    // Both looks can show the same modifier.
    assert_near(
        exact(&game, &rare(vec![]), &[HIDE, twice], &all_of(&[&[0]]))?,
        1.0 - (5.0 / 6.0) * (5.0 / 6.0),
    );
    Ok(())
}

#[test]
fn several_hidden_modifiers_fill_the_open_sides() -> TestResult {
    let game = game(&[affix(Prefix, "A", 1), affix(Prefix, "B", 3)])?;
    let hide = Step::AddUnrevealed {
        count: RollCount::Total(CountChances(vec![(1, 1), (2, 1)])),
        slot: Some(Slot::Prefix),
    };
    // One or two of the two modifiers are on the item.
    assert_near(
        exact(
            &game,
            &rare(vec![]),
            &[hide, show(1), show(1)],
            &all_of(&[&[0]]),
        )?,
        1.0 / 2.0 * (1.0 / 4.0) + 1.0 / 2.0,
    );
    Ok(())
}
