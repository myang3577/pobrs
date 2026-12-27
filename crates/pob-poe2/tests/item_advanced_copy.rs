//! Item text that the game copies with the details of the modifiers.

#[path = "common/item.rs"]
mod common_item;
#[path = "common/parser.rs"]
mod common_parser;

use pob_poe2::item::{LineFlag, ModLine};

use common_item::parse_item;

fn lines(lines: &[ModLine]) -> Vec<&str> {
    lines.iter().map(|line| line.line.as_str()).collect()
}

#[test]
fn reads_the_modifiers_that_the_game_copies_with_details() {
    let item = parse_item(
        "Item Class: Rings\nRarity: Rare\nGale Loop\nRuby Ring\n--------\nItem Level: 80\n--------\n\
         { Implicit Modifier — Elemental, Fire, Resistance }\n+25(20-30)% to Fire Resistance\n\
         --------\n{ Prefix Modifier \"Hale\" (Tier: 1) — Life }\n+18(10-19) to maximum Life\n\
         { Desecrated Suffix Modifier \"of the Fox\" (Tier: 1) }\n-12(-15--10) to Dexterity\n\
         +7(7) to Strength\n--------\n{ Suffix Modifier \"of Light\" }\n--------\n+5 to Intelligence",
    );
    assert_eq!(lines(&item.implicit_lines), ["+25% to Fire Resistance"]);
    assert_eq!(
        item.implicit_lines[0].tags,
        ["elemental", "fire", "resistance"]
    );
    assert_eq!(
        lines(&item.explicit_lines),
        [
            "+18 to maximum Life",
            "-12 to Dexterity",
            "+7 to Strength",
            "+5 to Intelligence"
        ]
    );
    let flags: Vec<Vec<LineFlag>> = item
        .explicit_lines
        .iter()
        .map(|line| line.flags.iter().copied().collect())
        .collect();
    let suffix = vec![LineFlag::Desecrated, LineFlag::Suffix];
    assert_eq!(
        flags,
        [vec![LineFlag::Prefix], suffix.clone(), suffix, vec![]]
    );
}
