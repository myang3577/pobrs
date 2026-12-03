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
