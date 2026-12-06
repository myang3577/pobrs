//! In-game text sections after the last separator and `ModRange` id offsets.

use pob_poe1::item::ParsedItem;

fn texts(lines: &[pob_poe1::item::ItemModLine]) -> Vec<&str> {
    lines.iter().map(|line| line.text.as_str()).collect()
}

#[test]
fn drops_jewel_instruction_section() {
    let item = ParsedItem::parse(
        "Item Class: Jewels\nRarity: Rare\nDoom Eye\nCobalt Jewel\n--------\nItem Level: 84\n\
         --------\n+20 to Strength\n+30 to maximum Life\n--------\n\
         Place into an allocated Jewel Socket on the Passive Skill Tree. Right click to \
         remove from the Socket.\n",
    );
    assert_eq!(
        texts(&item.explicit_mods),
        ["+20 to Strength", "+30 to maximum Life"]
    );
}

#[test]
fn drops_unique_flavour_text() {
    let item = ParsedItem::parse(
        "Item Class: Rings\nRarity: Unique\nTest Band\nIron Ring\n--------\nItem Level: 80\n\
         --------\n+20 to Strength\n--------\nThe Black Sun rises,\nand the world forgets.\n\
         --------\nRight click to apply this item to another.\n",
    );
    assert_eq!(texts(&item.explicit_mods), ["+20 to Strength"]);
    assert_eq!(item.implicit_mods, [] as [pob_poe1::item::ItemModLine; 0]);
}

#[test]
fn keeps_unparsed_lines_inside_explicit_section() {
    let item = ParsedItem::parse(
        "Item Class: Rings\nRarity: Rare\nName\nIron Ring\n--------\nItem Level: 80\n\
         --------\n+20 to Strength\nSome unsupported modifier text\n--------\nFlavour.\n",
    );
    assert_eq!(
        texts(&item.explicit_mods),
        ["+20 to Strength", "Some unsupported modifier text"]
    );
}

#[test]
fn implicit_count_before_separator_is_not_a_mod() {
    let item = ParsedItem::parse(
        "Rarity: Rare\nIron Beads\nGold Amulet\nItem Level: 60\nImplicits: 1\n--------\n\
         +12 to Dexterity\n--------\n+30 to maximum Life\n--------\nFlavour.\n",
    );
    assert_eq!(texts(&item.implicit_mods), ["+12 to Dexterity"]);
    assert_eq!(texts(&item.explicit_mods), ["+30 to maximum Life"]);
}

#[test]
fn keeps_unparsed_lines_in_first_section_after_implicit_count() {
    let item = ParsedItem::parse(
        "Rarity: Rare\nIron Beads\nGold Amulet\nItem Level: 60\nImplicits: 0\n--------\n\
         +30 to maximum Life\nSome unsupported modifier text\n--------\nFlavour.\n",
    );
    assert_eq!(
        texts(&item.explicit_mods),
        ["+30 to maximum Life", "Some unsupported modifier text"]
    );
}

#[test]
fn unidentified_line_is_not_a_mod() {
    let item = ParsedItem::parse(
        "Item Class: Rings\nRarity: Rare\nIron Ring\n--------\nItem Level: 80\n--------\n\
         Unidentified\n",
    );
    assert!(item.implicit_mods.is_empty() && item.explicit_mods.is_empty());
}
