//! Mod line tags, flags, variants, and ranges.

use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::item::{ItemBases, ParsedItem};

use crate::{parse, parse_raw_with, raw};

#[test]
fn tags_prefix() {
    let item = parse("{tags:life,physical_damage}+8 to Strength");
    assert_eq!(item.explicit_mods[0].tags.tags, ["life", "physical_damage"]);
    assert_eq!(item.explicit_mods[0].text, "+8 to Strength");
}

#[test]
fn variant_prefix() {
    let item = parse(
        "Variant: a\nVariant: b\nVariant: c\nSelected Variant: 2\n\
         {variant:1}+8 to Strength\n{variant:2,3}+10 to Strength",
    );
    assert_eq!(item.selected_variant, Some(2));
    assert_eq!(item.explicit_mods[0].tags.variant, Some(vec![1]));
    assert_eq!(item.explicit_mods[1].tags.variant, Some(vec![2, 3]));
    assert!(!item.mod_line_active(&item.explicit_mods[0].tags));
    assert!(item.mod_line_active(&item.explicit_mods[1].tags));
}

#[test]
fn alt_variant_activates_lines() {
    let item = parse(
        "Variant: a\nVariant: b\nVariant: c\nHas Alt Variant: true\nSelected Variant: 1\n\
         Selected Alt Variant: 3\n{variant:3}+8 to Strength\n{variant:2}+9 to Strength",
    );
    assert!(item.mod_line_active(&item.explicit_mods[0].tags));
    assert!(!item.mod_line_active(&item.explicit_mods[1].tags));
}

#[test]
fn duplicate_variants_count_twice() {
    let item = parse(
        "Variant: a\nVariant: b\nHas Alt Variant: true\nAllow Duplicate Variants: true\n\
         Selected Variant: 2\nSelected Alt Variant: 2\n{variant:2}+8 to Strength",
    );
    assert_eq!(item.mod_line_variant_count(&item.explicit_mods[0].tags), 2);
}

#[test]
fn range_prefix() {
    let item = parse("{range:0.8}+(8-12) to Strength");
    let line = &item.explicit_mods[0];
    assert_eq!(line.tags.range, Some(0.8));
    assert_eq!(line.text, "+(8-12) to Strength");
    assert!(item.advanced_copy);
}

#[test]
fn default_range_is_half() {
    assert_eq!(
        parse("+8 to Strength").explicit_mods[0].tags.range,
        Some(0.5)
    );
}

#[test]
fn line_flags_by_prefix_and_suffix() {
    type Flag = fn(&pob_poe1::item::ItemModTags) -> bool;
    let cases: [(&str, Flag); 7] = [
        ("crafted", |t| t.crafted),
        ("fractured", |t| t.fractured),
        ("custom", |t| t.custom),
        ("eater", |t| t.eater),
        ("exarch", |t| t.exarch),
        ("synthesis", |t| t.synthesis),
        ("unscalable", |t| t.unscalable),
    ];
    for (name, flag) in cases {
        let item = parse(&format!("{{{name}}}+8 to Strength"));
        assert!(flag(&item.explicit_mods[0].tags), "{{{name}}}");
    }
    for (name, flag) in cases.iter().take(2) {
        let item = parse(&format!("+8 to Strength ({name})"));
        assert!(flag(&item.explicit_mods[0].tags), "({name})");
        assert_eq!(item.explicit_mods[0].text, "+8 to Strength");
    }
    let item = parse("+8 to Strength - Unscalable Value");
    assert!(item.explicit_mods[0].tags.unscalable);
    assert_eq!(item.explicit_mods[0].text, "+8 to Strength");
}

#[test]
fn section_flags_choose_the_list() {
    let item = parse("{crucible}+8 to Strength");
    assert!(item.crucible_mods[0].tags.crucible);
    let item = parse("+8 to Strength (crucible)");
    assert_eq!(item.crucible_mods.len(), 1);
    let item = parse("{scourge}+8 to Strength");
    assert!(item.scourge_mods[0].tags.scourge);
    let item = parse("+8 to Strength (scourge)");
    assert_eq!(item.scourge_mods.len(), 1);
    let item = parse("+8 to Strength (implicit)");
    assert!(item.implicit_mods[0].tags.implicit);
    let item = parse("+8 to Strength (enchant)");
    assert_eq!(item.enchants.len(), 1);
    assert!(item.enchants[0].tags.crafted && item.enchants[0].tags.implicit);
}

#[test]
fn disabled_and_mutated_lines() {
    assert!(
        parse("{disabled}+100 to maximum Life").explicit_mods[0]
            .tags
            .disabled
    );
    let item = crate::parse_raw("Rarity: Unique\nMageblood\nHeavy Belt\n{mutated}+8 to Strength\n");
    assert!(item.foulborn);
    assert_eq!(item.title.as_deref(), Some("Foulborn Mageblood"));
    assert_eq!(item.name, "Foulborn Mageblood, Heavy Belt");
}

#[test]
fn reminder_text_is_not_a_modifier() {
    let item = parse("+8 to Strength\n(This is reminder\ntext that spans lines)\n+9 to Dexterity");
    assert_eq!(item.explicit_mods.len(), 2);
}

#[test]
fn rolls_in_advanced_copy_ranges() {
    let item = crate::parse_raw(&raw("+30(20-40)% to Fire Resistance", "Plate Vest"));
    let line = &item.explicit_mods[0];
    assert_eq!(line.text, "+(20-40)% to Fire Resistance");
    assert_eq!(line.tags.range, Some(0.5));
    assert!(line.tags.range_from_value);
    let item = parse("+36(20-40)% to Fire Resistance");
    assert_eq!(item.explicit_mods[0].tags.range, Some(0.8));
}

#[test]
fn independent_rolls_keep_values() {
    let item = parse("Adds 5(1-10) to 90(80-100) Fire Damage");
    assert_eq!(item.explicit_mods[0].text, "Adds 5 to 90 Fire Damage");
}

#[test]
fn fixed_base_values_and_enum_ranges() {
    let item = parse("+10(10)% to Cold Resistance");
    assert_eq!(item.explicit_mods[0].text, "+10% to Cold Resistance");
    let item = parse("Has a (Cold-Fire) Aura");
    assert_eq!(item.explicit_mods[0].text, "Has a Aura");
}

/// Item bases with the catalysts of the exported game data, after `edit` changes its JSON.
fn catalyst_bases(
    edit: impl FnOnce(&mut serde_json::Value),
) -> Result<ItemBases, serde_json::Error> {
    let mut json = pob_fixtures::complete_game_data(
        serde_json::json!({"game": "poe1", "upstream_commit": "test"}),
    );
    edit(&mut json);
    let bundle: GameDataBundle = serde_json::from_value(json)?;
    Ok(ItemBases::from_bundle(&bundle))
}

#[test]
fn catalyst_scalar_applies_to_matching_tags() -> Result<(), serde_json::Error> {
    let bases = catalyst_bases(|_| {})?;
    let item = parse_raw_with(
        &raw(
            "Catalyst: Prismatic\nCatalystQuality: 20\n{tags:resistance}+10% to Fire Resistance\n\
             {tags:life}+8 to maximum Life",
            "Plate Vest",
        ),
        &bases,
    );
    assert_eq!(item.catalyst.as_deref(), Some("JewelleryResistanceQuality"));
    assert_eq!(item.explicit_mods[0].tags.value_scalar, Some(1.2));
    assert_eq!(item.explicit_mods[1].tags.value_scalar, Some(1.0));
    let item = parse_raw_with(
        &raw(
            "Quality (Life and Mana Modifiers): +10% (augmented)",
            "Plate Vest",
        ),
        &bases,
    );
    assert_eq!(item.catalyst.as_deref(), Some("JewelleryResourceQuality"));
    assert_eq!(item.catalyst_quality, Some(10));
    // The game names the Turbulent quality `Elemental Damage`; upstream's list has `Elemental`.
    let item = parse_raw_with(
        &raw("Quality (Elemental Damage Modifiers): +20%", "Plate Vest"),
        &bases,
    );
    assert_eq!(item.catalyst.as_deref(), Some("JewelleryElementalQuality"));
    Ok(())
}

#[test]
fn catalyst_names_come_from_the_game_data() -> Result<(), serde_json::Error> {
    let text = raw(
        "Catalyst: Coarse\n{tags:attack}+10 to Accuracy Rating",
        "Plate Vest",
    );
    let item = parse_raw_with(&text, &catalyst_bases(|_| {})?);
    assert_eq!(item.catalyst, None);
    assert_eq!(item.explicit_mods[0].tags.value_scalar, Some(1.0));
    let renamed = catalyst_bases(|json| {
        if let Some(catalysts) = json["catalysts"].as_array_mut() {
            for catalyst in catalysts {
                if catalyst["name"] == "Abrasive" {
                    catalyst["name"] = "Coarse".into();
                }
            }
        }
    })?;
    let item = parse_raw_with(&text, &renamed);
    assert_eq!(item.catalyst.as_deref(), Some("JewelleryAttackQuality"));
    assert_eq!(item.explicit_mods[0].tags.value_scalar, Some(1.2));
    Ok(())
}

#[test]
fn advanced_copy_headers_add_flags_and_tags() {
    let text = "Rarity: Rare\nName\nPlate Vest\n--------\nItem Level: 80\n--------\n\
        { Prefix Modifier \"Hale\" (Tier: 1) - Life }\n+50(40-60) to maximum Life\n\
        { Fractured Suffix Modifier \"of Fire\" (Tier: 2) - Elemental, Fire, Resistance }\n\
        +30% to Fire Resistance\n\
        { Master Crafted Prefix Modifier \"Upgraded\" - Mana }\n+20 to maximum Mana\n";
    let item = crate::parse_raw(text);
    assert!(item.advanced_copy);
    assert_eq!(item.explicit_mods.len(), 3);
    // Fractured lines sort first and crafted lines last.
    assert!(item.explicit_mods[0].tags.fractured && item.explicit_mods[0].tags.suffix);
    assert_eq!(
        item.explicit_mods[0].tags.tags,
        ["elemental", "fire", "resistance"]
    );
    assert!(item.explicit_mods[2].tags.crafted);
    assert_eq!(item.explicit_mods[1].tags.range, Some(0.5));
}

#[test]
fn in_game_sections_split_implicit_and_explicit() {
    let text = "Item Class: Body Armours\nRarity: Rare\nDoom Shell\nPlate Vest\n--------\n\
        Item Level: 80\n--------\n+10 to Strength (implicit)\n--------\n+50 to maximum Life\n\
        +20% to Fire Resistance\n--------\nCorrupted\n";
    let item = crate::parse_raw(text);
    assert_eq!(item.item_class.as_deref(), Some("Body Armours"));
    assert_eq!(item.implicit_mods.len(), 1);
    assert_eq!(item.explicit_mods.len(), 2);
    assert!(item.corrupted);
}

#[test]
fn mod_ranges_apply_in_list_order() {
    use pob_core::build_xml::{ModRange, RawItem};
    let raw_item = RawItem {
        id: 1,
        variant: None,
        variant_alt: None,
        variant_alt2: None,
        variant_alt3: None,
        variant_alt4: None,
        variant_alt5: None,
        text: raw(
            "Implicit\u{73}: 1\n+(1-10) to Strength\n+(5-9) to Dexterity\n+(2-4) to Intelligence",
            "Plate Vest",
        ),
        mod_ranges: vec![
            ModRange { id: 1, range: 0.1 },
            ModRange { id: 2, range: 0.2 },
            ModRange { id: 3, range: 0.3 },
        ],
        unmodeled: pob_core::build_xml::Unmodeled::default(),
    };
    let item = crate::parse_from_raw_item(&raw_item, &ItemBases::default());
    assert_eq!(item.implicit_mods[0].tags.range, Some(0.1));
    assert_eq!(item.explicit_mods[0].tags.range, Some(0.2));
    assert_eq!(item.explicit_mods[1].tags.range, Some(0.3));
    let controls = item.control_meta();
    assert_eq!(
        controls
            .rollable_mods
            .iter()
            .map(|line| line.line_id)
            .collect::<Vec<_>>(),
        [1, 2, 3]
    );
    assert!(
        controls
            .rollable_mods
            .iter()
            .all(|line| line.uses_legacy_mod_range)
    );
    // More ranges than lines means the ids are stale. Keep text ranges.
    let mut stale = raw_item.clone();
    stale.mod_ranges.push(ModRange { id: 4, range: 0.9 });
    let item = crate::parse_from_raw_item(&stale, &ItemBases::default());
    assert_eq!(item.explicit_mods[0].tags.range, Some(0.5));
    assert!(!item.control_meta().rollable_mods[1].uses_legacy_mod_range);
}

#[test]
fn control_rolls_use_poe1_mod_range_ids_and_effective_ranges() {
    use pob_core::build_xml::ModRange;
    let mut item = parse(
        "{crucible}+(5-10) to Dexterity\n{implicit}{range:0.5}+(10-20) to Strength\n\
         {scourge}+5 to Intelligence\n{enchant}+(10-20) to maximum Life\n+12(10-20) to maximum Mana",
    );
    assert_eq!(item.control_meta().rollable_mods[1].range, 0.5);
    item.apply_mod_ranges(&[
        ModRange { id: 3, range: 0.75 },
        ModRange { id: 4, range: 1.0 },
    ]);
    let controls = item.control_meta();
    let ids_and_text: Vec<_> = controls
        .rollable_mods
        .iter()
        .map(|line| (line.line_id, line.text.as_str()))
        .collect();
    assert_eq!(
        ids_and_text,
        [
            (1, "+(10-20) to maximum Life"),
            (3, "+(10-20) to Strength"),
            (4, "+(10-20) to maximum Mana"),
            (5, "+(5-10) to Dexterity"),
        ]
    );
    let rolls = &controls.rollable_mods;
    assert_eq!(rolls[1].range, 0.75);
    assert!(rolls[1].uses_legacy_mod_range);
    assert_eq!(rolls[2].range, 0.2);
    assert!(rolls[2].range_from_value);
    assert!(!rolls[2].uses_legacy_mod_range);
}

#[test]
fn raw_item_attributes_seed_variants() {
    use pob_core::build_xml::RawItem;
    let raw_item = RawItem {
        id: 1,
        variant: Some(2),
        variant_alt: Some(1),
        variant_alt2: None,
        variant_alt3: None,
        variant_alt4: None,
        variant_alt5: None,
        text: "Rarity: Unique\nName\nPlate Vest\nVariant: a\nVariant: b\n{variant:2}+8 to Strength"
            .to_owned(),
        mod_ranges: Vec::new(),
        unmodeled: pob_core::build_xml::Unmodeled::default(),
    };
    let item = crate::parse_from_raw_item(&raw_item, &ItemBases::default());
    assert_eq!(item.selected_variant, Some(2));
    assert_eq!(item.selected_variant_alt[0], Some(1));
    assert!(item.mod_line_active(&item.explicit_mods[0].tags));
    assert_eq!(item.control_meta().selected_variant, Some(2));

    let overridden = RawItem {
        text: raw_item
            .text
            .replace("Variant: b\n", "Variant: b\nSelected Variant: 1\n"),
        ..raw_item
    };
    let controls = crate::parse_from_raw_item(&overridden, &ItemBases::default()).control_meta();
    assert_eq!(controls.selected_variant, Some(1));
    assert!(controls.has_alt_variant[0]);
    assert_eq!(controls.selected_variant_alt[0], Some(1));
    assert_eq!(controls.variant_options[1].id, 2);
    assert_eq!(controls.variant_options[1].label, "b");
}

#[test]
fn variant_groups_select_distinct_variants() {
    let item = parse(
        "Version: Old\nVersion: New\nVariant: A\nVariant: B\nSelected Version: 2\n\
         {variant:1}{group:1}+1 to Strength\n{variant:2}{group:1}+2 to Strength\n\
         {variant:1}{group:2}+3 to Strength\n{variant:2}{group:2}+4 to Strength",
    );
    let selection = &item.variant_selection;
    assert!(selection.uses_variant_groups);
    assert_eq!(&item.control_meta().variant_selection, selection);
    assert_eq!(selection.selected_version, Some(2));
    assert_eq!(selection.group_selections.get(&1), Some(&1));
    assert_eq!(selection.group_selections.get(&2), Some(&2));
    assert_eq!(item.variant_group_options(1, true), [1]);
    assert!(item.mod_line_active(&item.explicit_mods[0].tags));
    assert!(!item.mod_line_active(&item.explicit_mods[1].tags));
}

/// Saved IDs and texts of the rollable lines.
fn rollable_ids(item: &ParsedItem) -> Vec<(usize, String)> {
    item.control_meta()
        .rollable_mods
        .into_iter()
        .map(|line| (line.line_id, line.text))
        .collect()
}

#[test]
fn control_rolls_skip_inactive_and_disabled_lines_but_keep_their_ids() {
    let text = "Variant: A\nVariant: B\nSelected Variant: 1\n{variant:1}+(10-20) to Strength\n\
                {variant:2}+(30-40) to Strength\n{disabled}+(5-10) to Dexterity\n\
                +(1-5) to Intelligence";
    let first = [
        (1, "+(10-20) to Strength".to_owned()),
        (4, "+(1-5) to Intelligence".to_owned()),
    ];
    assert_eq!(rollable_ids(&parse(text)), first);
    let second = parse(&text.replace("Selected Variant: 1", "Selected Variant: 2"));
    assert_eq!(
        rollable_ids(&second)[0],
        (2, "+(30-40) to Strength".to_owned())
    );
}

#[test]
fn control_rolls_follow_variant_group_selection() {
    let item = parse(
        "Version: Old\nVersion: New\nVariant: A\nVariant: B\nSelected Version: 2\n\
         {variant:1}{group:1}+(1-2) to Strength\n{variant:2}{group:1}+(3-4) to Strength\n\
         {variant:1}{group:2}+(5-6) to Strength\n{variant:2}{group:2}+(7-8) to Strength",
    );
    assert_eq!(
        rollable_ids(&item),
        [
            (1, "+(1-2) to Strength".to_owned()),
            (4, "+(7-8) to Strength".to_owned()),
        ]
    );
}
