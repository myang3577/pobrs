use std::collections::BTreeMap;

use super::*;

fn query_mod(text: &str) -> QueryMod {
    QueryMod {
        trade_id: "explicit.stat_1".to_owned(),
        text: text.to_owned(),
        sign: None,
        inverse_key: None,
        invert_on_negative: false,
        use_positive_sign: false,
        override_line: None,
        override_singular: None,
        override_plural: None,
        ranges: BTreeMap::new(),
    }
}

#[test]
fn tests_the_middle_of_the_range_rounded_up() {
    assert_eq!(tested_value([10.0, 25.0]).to_string(), "18");
    assert_eq!(tested_value([1.0, 1.0]).to_string(), "1");
    assert_eq!(tested_value([-30.0, -10.0]).to_string(), "-20");
}

#[test]
fn writes_poe1_lines_with_their_sign_and_overrides() {
    let life = query_mod("+# to maximum Life");
    assert_eq!(
        test_line(Game::Poe1, &life, [10.0, 49.0]),
        "+30 to maximum Life"
    );
    let reduced = QueryMod {
        sign: Some("-".to_owned()),
        ..query_mod("#% reduced Mana Cost of Skills")
    };
    assert_eq!(
        test_line(Game::Poe1, &reduced, [4.0, 6.0]),
        "-5% reduced Mana Cost of Skills"
    );
    let curse = QueryMod {
        override_singular: Some("You can apply an additional Curse".to_owned()),
        ..query_mod("You can apply # additional Curses")
    };
    assert_eq!(
        test_line(Game::Poe1, &curse, [1.0, 1.0]),
        "You can apply an additional Curse"
    );
    assert_eq!(
        test_line(Game::Poe1, &curse, [2.0, 2.0]),
        "You can apply 2 additional Curses"
    );
    let block = QueryMod {
        override_line: Some("+#% Chance to Block".to_owned()),
        ..query_mod("+#% Chance to Block (Shields)")
    };
    assert_eq!(
        test_line(Game::Poe1, &block, [4.0, 6.0]),
        "+5% Chance to Block"
    );
}

#[test]
fn writes_poe2_lines_with_signs_and_inverted_words() {
    let life = query_mod("+# to maximum Life");
    assert_eq!(
        test_line(Game::Poe2, &life, [10.0, 49.0]),
        "+30 to maximum Life"
    );
    assert_eq!(
        test_line(Game::Poe2, &life, [-30.0, -10.0]),
        "-20 to maximum Life"
    );
    let positive = QueryMod {
        use_positive_sign: true,
        ..query_mod("Small Passive Skills in Radius also grant # to maximum Mana")
    };
    assert_eq!(
        test_line(Game::Poe2, &positive, [8.0, 8.0]),
        "Small Passive Skills in Radius also grant +8 to maximum Mana"
    );
    let speed = QueryMod {
        invert_on_negative: true,
        ..query_mod("#% increased Movement Speed")
    };
    assert_eq!(
        test_line(Game::Poe2, &speed, [-10.0, -6.0]),
        "8% reduced Movement Speed"
    );
    let local = query_mod("Adds # to # Physical Damage (Local)");
    assert_eq!(
        test_line(Game::Poe2, &local, [5.0, 9.0]),
        "Adds 7 to 7 Physical Damage"
    );
    let slots = QueryMod {
        override_plural: Some("+# Charm Slots".to_owned()),
        ..query_mod("+# Charm Slot")
    };
    assert_eq!(test_line(Game::Poe2, &slots, [1.0, 1.0]), "+1 Charm Slot");
    assert_eq!(test_line(Game::Poe2, &slots, [2.0, 2.0]), "+2 Charm Slots");
}

#[test]
fn writes_a_rare_item_of_the_base() {
    let base = TestBase::of(Game::Poe1, None, false);
    assert_eq!(
        base.item_text(["+30 to maximum Life"]),
        "Rarity: RARE\nStat Tester\nUnset Amulet\nImplicits: 0\n+30 to maximum Life"
    );
    let radius = TestBase::of(Game::Poe2, Some("Diamond"), true);
    assert_eq!(
        radius.item_text([]),
        "Rarity: RARE\nStat Tester\nTime-Lost Sapphire\nRadius: Small\nImplicits: 0"
    );
    assert_eq!(TestBase::of(Game::Poe2, None, false).name, "Diamond");
}
