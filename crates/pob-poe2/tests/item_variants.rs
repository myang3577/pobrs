//! In-game trailing sections, versions, variant groups, base and alternate variants, and
//! `from_raw_item` with `<ModRange>` values.

use pob_core::build_xml::{ModRange, RawItem};
use pob_poe2::item::{Item, parse_item};

/// Texts of the lines that the selection shows.
fn active(item: &Item) -> Vec<String> {
    item.active_lines().iter().map(|line| line.text()).collect()
}

#[test]
fn drops_jewel_instruction_section() {
    let item = parse_item(
        "Item Class: Jewels\nRarity: Rare\nDoom Eye\nRuby\n--------\nItem Level: 82\n--------\n\
         +20 to Strength\n+30 to maximum Life\n--------\n\
         Place into an allocated Jewel Socket on the Passive Skill Tree. Right click to \
         remove from the Socket.\n",
    );
    let lines: Vec<&str> = item
        .explicit_lines
        .iter()
        .map(|l| l.line.as_str())
        .collect();
    assert_eq!(lines, ["+20 to Strength", "+30 to maximum Life"]);
}

#[test]
fn drops_unique_flavour_text() {
    let item = parse_item(
        "Item Class: Amulets\nRarity: Unique\nTest Necklace\nJade Amulet\n--------\n\
         Item Level: 80\n--------\n+20 to Strength\n--------\nThe Black Sun rises,\n\
         and the world forgets.\n--------\nRight click to apply this item to another.\n",
    );
    let lines: Vec<&str> = item
        .explicit_lines
        .iter()
        .map(|l| l.line.as_str())
        .collect();
    assert_eq!(lines, ["+20 to Strength"]);
}

#[test]
fn keeps_unparsed_lines_inside_the_explicit_section() {
    let item = parse_item(
        "Item Class: Amulets\nRarity: Rare\nName\nJade Amulet\n--------\nItem Level: 80\n\
         --------\n+20 to Strength\nSome unsupported modifier text\n--------\nFlavour.\n",
    );
    assert_eq!(item.explicit_lines.len(), 2);
}

#[test]
fn version_tags_follow_selected_version() {
    let text = "Rarity: Unique\nTest Necklace\nJade Amulet\nVersion: Old\nVersion: New\n\
                {version:1}+10 to Strength\n{version:2}+20 to Strength\n+5 to Dexterity";
    assert_eq!(
        active(&parse_item(text)),
        ["+20 to Strength", "+5 to Dexterity"]
    );
    let old = parse_item(&text.replace("Version: New\n", "Version: New\nSelected Version: 1\n"));
    assert_eq!(active(&old), ["+10 to Strength", "+5 to Dexterity"]);
}

#[test]
fn variant_groups_select_distinct_variants() {
    let item = parse_item(
        "Rarity: Unique\nTest Necklace\nJade Amulet\nVersion: Old\nVersion: New\nVariant: Cold\n\
         Variant: Fire\nSelected Version: 2\n{variant:1}{group:1}+1 to Strength\n\
         {variant:2}{group:1}+2 to Strength\n{group:2}{variant:1}+3 to Strength\n\
         {group:2}{variant:2}+4 to Strength",
    );
    let selection = &item.variant_selection;
    assert!(item.uses_versioned_or_grouped_variants());
    assert_eq!(&item.control_meta().variant_selection, selection);
    let chosen: Vec<_> = selection.group_selections.iter().collect();
    assert_eq!(chosen, [(&1, &1), (&2, &2)]);
    assert_eq!(selection.selected_version, Some(2));
    assert_eq!(item.variant_group_options(1, true), [1]);
    assert_eq!(active(&item), ["+1 to Strength", "+4 to Strength"]);
}

#[test]
fn selected_variant_group_line_sets_the_selection() {
    let item = parse_item(
        "Rarity: Unique\nTest Necklace\nJade Amulet\nVariant: A\nVariant: B\n\
         Selected Variant Group: 1 = 2\n{variant:1}{group:1}+1 to Strength\n\
         {variant:2}{group:1}+2 to Strength",
    );
    assert_eq!(active(&item), ["+2 to Strength"]);
}

#[test]
fn base_variant_tags_follow_selected_base() {
    let text = "Rarity: Unique\nTest Necklace\nJade Amulet\nBase Variant: Jade Amulet\n\
                Base Variant: Lapis Amulet\n{base:1}+1 to Strength\n{base:2}+2 to Strength\n\
                +3 to Dexterity";
    assert_eq!(
        active(&parse_item(text)),
        ["+1 to Strength", "+3 to Dexterity"]
    );
    let lapis = parse_item(&text.replace(
        "Base Variant: Lapis Amulet\n",
        "Base Variant: Lapis Amulet\nSelected Base Variant: 2\n",
    ));
    assert_eq!(active(&lapis), ["+2 to Strength", "+3 to Dexterity"]);
}

#[test]
fn alternate_variants_activate_lines() {
    let item = parse_item(
        "Rarity: Unique\nTest Necklace\nJade Amulet\nVariant: a\nVariant: b\nVariant: c\n\
         Variant: d\nSelected Variant: 1\nHas Alt Variant: true\nSelected Alt Variant: 3\n\
         Has Alt Variant Two: true\nSelected Alt Variant Two: 4\n{variant:1}+1 to Strength\n\
         {variant:2}+2 to Strength\n{variant:3}+3 to Strength\n{variant:4}+4 to Strength",
    );
    assert_eq!(item.selected_variant_alt[..2], [Some(3), Some(4)]);
    assert_eq!(
        active(&item),
        ["+1 to Strength", "+3 to Strength", "+4 to Strength"]
    );
}

fn raw_item(text: &str) -> RawItem {
    RawItem {
        id: 1,
        variant: None,
        variant_alt: None,
        variant_alt2: None,
        variant_alt3: None,
        variant_alt4: None,
        variant_alt5: None,
        text: text.to_owned(),
        mod_ranges: Vec::new(),
    }
}

#[test]
fn from_raw_item_applies_variant_attributes() {
    let raw = RawItem {
        variant: Some(1),
        variant_alt: Some(3),
        ..raw_item(
            "Rarity: Unique\nTest Necklace\nJade Amulet\nVariant: a\nVariant: b\nVariant: c\n\
             {variant:1}+1 to Strength\n{variant:2}+2 to Strength\n{variant:3}+3 to Strength",
        )
    };
    let item = Item::from_raw_item(&raw);
    assert_eq!(active(&item), ["+1 to Strength", "+3 to Strength"]);
    assert_eq!(item.control_meta().selected_variant, Some(1));
    let overridden = RawItem {
        text: raw
            .text
            .replace("Variant: c\n", "Variant: c\nSelected Variant: 2\n"),
        ..raw.clone()
    };
    let controls = Item::from_raw_item(&overridden).control_meta();
    assert_eq!(controls.selected_variant, Some(2));
    assert!(controls.has_alt_variant[0]);
    assert_eq!(controls.selected_variant_alt[0], Some(3));
    assert_eq!(controls.variant_options[1].id, 2);
    assert_eq!(controls.variant_options[1].label, "b");
    // Without a `variantAlt` attribute the alternate stays off.
    let plain = Item::from_raw_item(&RawItem {
        variant_alt: None,
        ..raw
    });
    assert_eq!(active(&plain), ["+1 to Strength"]);
}

#[test]
fn from_raw_item_applies_mod_ranges_in_list_order() {
    let raw = RawItem {
        mod_ranges: vec![
            ModRange { id: 1, range: 0.0 },
            ModRange { id: 2, range: 1.0 },
            ModRange { id: 3, range: 0.25 },
        ],
        ..raw_item(
            "Rarity: Rare\nName\nJade Amulet\n@IMPL@: 1\n+(5-10) to Dexterity\n\
             +(10-20) to Strength\n+(10-20) to Intelligence"
                .replace("@IMPL@", concat!("Implicit", "s"))
                .as_str(),
        )
    };
    let item = Item::from_raw_item(&raw);
    assert_eq!(item.implicit_lines[0].range, Some(0.0));
    assert_eq!(item.explicit_lines[0].range, Some(1.0));
    assert_eq!(item.explicit_lines[1].range, Some(0.25));
    assert_eq!(item.implicit_lines[0].text(), "+5 to Dexterity");
    assert_eq!(item.explicit_lines[0].text(), "+20 to Strength");
}

#[test]
fn control_rolls_use_poe2_mod_range_ids_and_skip_rune_lines() {
    let raw = RawItem {
        mod_ranges: vec![ModRange { id: 2, range: 0.25 }],
        ..raw_item(
            "Rarity: Unique\nTest Necklace\nJade Amulet\n{enchant}+10 to Strength\n\
             {rune}+(5-10) to Dexterity\n{implicit}{range:0.5}+(10-20) to Intelligence\n\
             {range:0.5}+(10-20) to maximum Life",
        )
    };
    let item = Item::from_raw_item(&raw);
    assert_eq!(item.rune_lines.len(), 1);
    let rolls = item.control_meta().rollable_mods;
    assert_eq!(rolls.len(), 2);
    assert_eq!(rolls[0].line_id, 2);
    assert_eq!(rolls[0].text, "+(10-20) to Intelligence");
    assert_eq!(rolls[0].range, 0.25);
    assert!(rolls[0].uses_legacy_mod_range);
    assert_eq!(rolls[1].line_id, 3);
    assert_eq!(rolls[1].range, 0.5);
    assert!(!rolls[1].uses_legacy_mod_range);
}

/// Saved IDs of the rollable lines.
fn rollable_line_ids(text: &str) -> Vec<usize> {
    let rolls = parse_item(text).control_meta().rollable_mods;
    rolls.iter().map(|line| line.line_id).collect()
}

#[test]
fn control_rolls_keep_ids_of_inactive_and_disabled_lines() {
    let variants = "Rarity: Unique\nTest Ring\nRuby Ring\nVariant: Old\nVariant: New\n\
                    Selected Variant: 2\n{variant:1}{range:0.2}+(10-20) to maximum Life\n\
                    {variant:2}+(30-40) to maximum Life\n+(5-10) to Dexterity (disabled)\n\
                    +(1-5) to Intelligence";
    assert_eq!(rollable_line_ids(variants), [2, 4]);
    let old = variants.replace("Selected Variant: 2", "Selected Variant: 1");
    assert_eq!(rollable_line_ids(&old), [1, 4]);
    let groups = "Rarity: Unique\nTest Ring\nRuby Ring\nVersion: Old\nVersion: New\n\
                  Variant: A\nVariant: B\nSelected Version: 2\n+(1-2) to Strength\n\
                  {variant:1}{group:1}+(3-4) to Armour\n{variant:2}{group:1}+(5-6) to Armour\n\
                  {group:2}{variant:1}+(7-8) to Evasion\n{group:2}{variant:2}+(9-10) to Evasion";
    assert_eq!(rollable_line_ids(groups), [1, 2, 5]);
}

#[test]
fn mod_ranges_ignore_zero_and_out_of_range_ids() {
    let raw = RawItem {
        mod_ranges: vec![
            ModRange { id: 0, range: 0.0 },
            ModRange { id: 3, range: 1.0 },
        ],
        ..raw_item("Rarity: Rare\nName\nJade Amulet\n+(10-20) to Strength\n+(5-9) to Dexterity")
    };
    let item = Item::from_raw_item(&raw);
    assert_eq!(item.explicit_lines[0].range, None);
    assert_eq!(item.explicit_lines[1].range, None);
    let rolls = item.control_meta().rollable_mods;
    assert_eq!(rolls.len(), 2);
    assert!(rolls.iter().all(|line| !line.uses_legacy_mod_range));
}

#[test]
fn selected_alt_variant_text_overrides_the_attribute() {
    let raw = RawItem {
        variant: Some(1),
        variant_alt: Some(3),
        ..raw_item(
            "Rarity: Unique\nTest Necklace\nJade Amulet\nVariant: a\nVariant: b\nVariant: c\n\
             Selected Alt Variant: 2\n{variant:1}+1 to Strength\n{variant:2}+2 to Strength\n\
             {variant:3}+3 to Strength",
        )
    };
    let item = Item::from_raw_item(&raw);
    assert_eq!(item.control_meta().selected_variant_alt[0], Some(2));
    assert_eq!(active(&item), ["+1 to Strength", "+2 to Strength"]);
}
