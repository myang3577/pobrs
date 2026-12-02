//! Property lines (`TestItemParse_spec.lua`: Rarity through Influence).

use pob_poe1::item::{
    ItemInfluence, ItemRarity, ItemSocketGroup, ParseOptions, ParsedItem, SocketColor,
};

use pob_poe1::item::SocketColor::{A, B, G, R, W};

use crate::{parse, raw, sample_bases};

#[test]
fn rarity() {
    let rarity = |text: &str| ParsedItem::parse(text).rarity;
    assert_eq!(rarity("Rarity: Normal\nCoral Ring"), ItemRarity::Normal);
    assert_eq!(rarity("Rarity: Magic\nCoral Ring"), ItemRarity::Magic);
    assert_eq!(rarity("Rarity: Rare\nName\nCoral Ring"), ItemRarity::Rare);
    assert_eq!(
        rarity("Rarity: Unique\nName\nCoral Ring"),
        ItemRarity::Unique
    );
    assert_eq!(
        rarity("Rarity: Unique\nName\nCoral Ring\nFoil Unique (Verdant)"),
        ItemRarity::Relic
    );
    let relic = ParsedItem::parse("Rarity: Unique\nName\nCoral Ring\nFoil Unique (Verdant)");
    assert_eq!(relic.foil_type.as_deref(), Some("Verdant"));
}

#[test]
fn superior_and_synthesised_base_prefixes() {
    let options = sample_bases();
    for base in [
        "Superior Plate Vest",
        "Synthesised Plate Vest",
        "Superior Synthesised Plate Vest",
    ] {
        let item = ParsedItem::parse_with(&raw("", base), &options);
        assert_eq!(item.base_name.as_deref(), Some("Plate Vest"), "{base}");
    }
}

#[test]
fn title_base_and_name() {
    let item = ParsedItem::parse("Rarity: Rare\nPhoenix Paw\nIron Gauntlets\n");
    assert_eq!(item.title.as_deref(), Some("Phoenix Paw"));
    assert_eq!(item.base_name.as_deref(), Some("Iron Gauntlets"));
    assert_eq!(item.name, "Phoenix Paw, Iron Gauntlets");
}

#[test]
fn unique_id_item_level_and_quality() {
    let id = "40f9711d5bd7ad2bcbddaf71c705607aef0eecd3dcadaafec6c0192f79b82863";
    assert_eq!(
        parse(&format!("Unique ID: {id}")).unique_id.as_deref(),
        Some(id)
    );
    assert_eq!(parse("Item Level: 10").item_level, Some(10));
    assert_eq!(parse("Quality: 10").quality, Some(10));
    assert_eq!(parse("Quality: +12% (augmented)").quality, Some(12));
}

#[test]
fn sockets_group_by_link() {
    let item = parse("Sockets: R-G R-B-W A");
    let group = |sockets: &[SocketColor]| ItemSocketGroup {
        sockets: sockets.to_vec(),
    };
    assert_eq!(
        item.sockets,
        vec![group(&[R, G]), group(&[R, B, W]), group(&[A])]
    );
    let item = parse("Sockets: R-G-B-W R-R");
    assert_eq!(item.sockets.len(), 2);
    assert_eq!(item.sockets[0].sockets, vec![R, G, B, W]);
    assert_eq!(item.sockets[1].sockets, vec![R, R]);
}

#[test]
fn jewel_radius_and_limit() {
    let item = ParsedItem::parse_with(
        &raw("Radius: Large\nLimited to: 2", "Cobalt Jewel"),
        &sample_bases(),
    );
    assert_eq!(item.jewel_radius_label.as_deref(), Some("Large"));
    assert_eq!(item.limit, Some(2));
}

#[test]
fn variant_names() {
    let item = parse("Variant: Pre 3.19.0\nVariant: Current");
    assert_eq!(item.variant_list, ["Pre 3.19.0", "Current"]);
}

#[test]
fn talisman_tier() {
    let item = ParsedItem::parse(&raw("Talisman Tier: 3", "Rotfeather Talisman"));
    assert_eq!(item.talisman_tier, Some(3));
}

#[test]
fn defences() {
    assert_eq!(parse("Armour: 25").armour_base, Some(25));
    assert_eq!(parse("Armour: 25 (augmented)").armour_base, Some(25));
    assert_eq!(parse("Evasion Rating: 35").evasion_base, Some(35));
    assert_eq!(parse("Energy Shield: 15").energy_shield_base, Some(15));
    assert_eq!(parse("Ward: 180").ward_base, Some(180));
    assert_eq!(
        parse("ArmourBasePercentile: 0.5").armour_base_percentile,
        Some(0.5)
    );
    assert_eq!(
        parse("EvasionBasePercentile: 0.6").evasion_base_percentile,
        Some(0.6)
    );
    assert_eq!(
        parse("EnergyShieldBasePercentile: 0.7").energy_shield_base_percentile,
        Some(0.7)
    );
    assert_eq!(
        parse("WardBasePercentile: 0.8").ward_base_percentile,
        Some(0.8)
    );
}

#[test]
fn weapon_and_block_properties() {
    let item = parse(
        "Physical Damage: 11-20 (augmented)\nCritical Strike Chance: 5.50%\n\
         Attacks per Second: 1.45 (augmented)\nChance to Block: 25%",
    );
    assert_eq!(
        (item.weapon_phys_min, item.weapon_phys_max),
        (Some(11), Some(20))
    );
    assert_eq!(item.weapon_crit, Some(5.5));
    assert_eq!(item.weapon_aps, Some(1.45));
    assert_eq!(item.block_chance, Some(25));
}

#[test]
fn level_requirement_forms() {
    assert_eq!(parse("Requires Level 10").level_req, Some(10));
    assert_eq!(parse("Level: 10").level_req, Some(10));
    assert_eq!(parse("LevelReq: 10").level_req, Some(10));
    // Imported levels are ignored for socketed items.
    assert_eq!(parse("Level: 10\nSockets: R-R").level_req, None);
}

#[test]
fn attribute_requirements() {
    assert_eq!(parse("Dex: 100").dex_req, 100);
    assert_eq!(parse("Int: 101").int_req, 101);
    assert_eq!(parse("Str: 102").str_req, 102);
}

#[test]
fn alt_variants() {
    let body = "Variant: a\nVariant: b\nVariant: c\nVariant: d\nVariant: e\nVariant: f\n\
        Variant: g\nVariant: h\nVariant: i\nVariant: j\nVariant: k\nVariant: l\nVariant: m\n\
        Variant: n\nVariant: o\nHas Alt Variant: true\nHas Alt Variant Two: true\n\
        Has Alt Variant Three: true\nHas Alt Variant Four: true\nHas Alt Variant Five: true\n\
        Selected Variant: 10\nSelected Alt Variant: 11\nSelected Alt Variant Two: 12\n\
        Selected Alt Variant Three: 13\nSelected Alt Variant Four: 14\n\
        Selected Alt Variant Five: 15";
    let item = parse(body);
    assert_eq!(item.has_alt_variant, [true; 5]);
    assert_eq!(item.selected_variant, Some(10));
    assert_eq!(
        item.selected_variant_alt,
        [Some(11), Some(12), Some(13), Some(14), Some(15)]
    );
}

#[test]
fn selected_variant_is_clamped_to_variant_list() {
    let item = parse("Variant: a\nVariant: b\nSelected Variant: 9");
    assert_eq!(item.selected_variant, Some(2));
    let item = parse("Variant: a\nVariant: b");
    assert_eq!(item.selected_variant, Some(2));
}

#[test]
fn prefix_and_suffix_entries() {
    let item = parse("Prefix: {range:0.1}IncreasedLife1\nSuffix: {range:0.2}ColdResist1");
    assert_eq!(item.prefixes[0].mod_id, "IncreasedLife1");
    assert_eq!(item.prefixes[0].range, [0.1]);
    assert_eq!(item.suffixes[0].mod_id, "ColdResist1");
    assert_eq!(item.suffixes[0].range, [0.2]);
    let item = parse("Prefix: {fractured}Life1\nSuffix: None");
    assert!(item.prefixes[0].fractured);
    assert_eq!(item.prefixes[0].range, [0.5]);
    assert_eq!(item.suffixes[0].range.len(), 0);
}

#[test]
fn implicit_count_splits_lines() {
    let item = parse("Implicit\u{73}: 2\n+8 to Strength\n+10 to Intelligence\n+12 to Dexterity");
    let texts = |lines: &[pob_poe1::item::ItemModLine]| {
        lines.iter().map(|l| l.text.clone()).collect::<Vec<_>>()
    };
    assert_eq!(
        texts(&item.implicit_mods),
        ["+8 to Strength", "+10 to Intelligence"]
    );
    assert_eq!(texts(&item.explicit_mods), ["+12 to Dexterity"]);
}

#[test]
fn league_source_and_note() {
    assert_eq!(parse("League: Heist").league.as_deref(), Some("Heist"));
    assert_eq!(
        parse("Source: No longer obtainable").source.as_deref(),
        Some("No longer obtainable")
    );
    assert_eq!(
        parse("Note: ~price 1 chaos").note.as_deref(),
        Some("~price 1 chaos")
    );
}

#[test]
fn class_restriction() {
    assert_eq!(
        parse("Requires Class Witch").class_restriction.as_deref(),
        Some("Witch")
    );
    assert_eq!(
        parse("Class:: Witch").class_restriction.as_deref(),
        Some("Witch")
    );
    let item = parse(
        "Variant: Old\nVariant: New\nSelected Variant: 2\n+8 to Strength\n\
         {variant:1}Requires Class Witch\n{variant:2}Requires Class Templar",
    );
    assert_eq!(item.selected_variant, Some(2));
    assert_eq!(item.class_restriction.as_deref(), Some("Templar"));
}

#[test]
fn influences() {
    use ItemInfluence::{
        Crusader, EaterOfWorlds, Elder, Hunter, Redeemer, SearingExarch, Shaper, Warlord,
    };
    let cases = [
        ("Shaper Item", Shaper),
        ("Elder Item", Elder),
        ("Warlord Item", Warlord),
        ("Hunter Item", Hunter),
        ("Crusader Item", Crusader),
        ("Redeemer Item", Redeemer),
        ("Searing Exarch Item", SearingExarch),
        ("Eater of Worlds Item", EaterOfWorlds),
        ("Synthesised Item", ItemInfluence::Synthesised),
        ("Fractured Item", ItemInfluence::Fractured),
    ];
    for (line, expected) in cases {
        assert_eq!(parse(line).influences, [expected], "{line}");
    }
    let item = parse("Has Elder, Shaper and all Conqueror Influences");
    assert_eq!(item.influences, ItemInfluence::DEFAULT);
}

#[test]
fn short_flags() {
    assert!(parse("Split").split);
    assert!(parse("Mirrored").mirrored);
    assert!(parse("Corrupted").corrupted);
    assert!(parse("Crafted: true").crafted);
    assert!(parse("Unreleased: true").unreleased);
}

#[test]
fn long_flags() {
    assert!(parse("This item can be anointed by Cassia").can_be_anointed);
    assert!(parse("Can have a second Enchantment Modifier").can_have_two_enchants);
    assert!(parse("Can have 1 additional Enchantment Modifiers").can_have_two_enchants);
    let item = parse("Can have 2 additional Enchantment Modifiers");
    assert!(item.can_have_two_enchants && item.can_have_three_enchants);
    let item = parse("Can have 3 additional Enchantment Modifiers");
    assert!(item.can_have_two_enchants && item.can_have_three_enchants);
    assert!(item.can_have_four_enchants);
    assert!(
        parse("Has a Crucible Passive Skill Tree with only Support Passive Skills")
            .can_have_only_support_skills_crucible_tree
    );
    assert!(parse("Has a Crucible Passive Skill Tree").can_have_shield_crucible_tree);
    assert!(
        parse("Has a Two Handed Sword Crucible Passive Skill Tree")
            .can_have_two_handed_sword_crucible_tree
    );
    assert_eq!(parse("+1 Prefix Modifier allowed").prefix_limit, Some(1));
    assert_eq!(parse("-1 Suffix Modifier allowed").suffix_limit, Some(-1));
}

#[test]
fn two_toned_boots() {
    let options = sample_bases();
    let base =
        |body: &str| ParsedItem::parse_with(&raw(body, "Two-Toned Boots"), &options).base_name;
    assert_eq!(
        base("").as_deref(),
        Some("Two-Toned Boots (Armour/Energy Shield)")
    );
    assert_eq!(
        base("Armour: 10\nEnergy Shield: 10").as_deref(),
        Some("Two-Toned Boots (Armour/Energy Shield)")
    );
    assert_eq!(
        base("Armour: 10\nEvasion Rating: 10").as_deref(),
        Some("Two-Toned Boots (Armour/Evasion)")
    );
    assert_eq!(
        base("Evasion Rating: 10\nEnergy Shield: 10").as_deref(),
        Some("Two-Toned Boots (Evasion/Energy Shield)")
    );
}

#[test]
fn magic_two_toned_boots() {
    let options = sample_bases();
    let cases = [
        (
            "Stalwart Two-Toned Boots of Plunder",
            "Armour: 100\nEnergy Shield: 100",
            "Two-Toned Boots (Armour/Energy Shield)",
            "Stalwart ",
            " of Plunder",
        ),
        (
            "Sanguine Two-Toned Boots of the Phoenix",
            "Armour: 100\nEvasion Rating: 100",
            "Two-Toned Boots (Armour/Evasion)",
            "Sanguine ",
            " of the Phoenix",
        ),
        (
            "Stout Two-Toned Boots of the Lightning",
            "Evasion Rating: 100\nEnergy Shield: 100",
            "Two-Toned Boots (Evasion/Energy Shield)",
            "Stout ",
            " of the Lightning",
        ),
    ];
    for (name, props, base, prefix, suffix) in cases {
        let item = ParsedItem::parse_with(&format!("Rarity: Magic\n{name}\n{props}\n"), &options);
        assert_eq!(item.base_name.as_deref(), Some(base), "{name}");
        assert_eq!(
            (item.name_prefix.as_str(), item.name_suffix.as_str()),
            (prefix, suffix)
        );
    }
}

#[test]
fn magic_item_splits_name_around_base() {
    let text =
        "Rarity: MAGIC\nName Prefix Iron Gauntlets -> +50 ignite chance\n+50% chance to Ignite\n";
    let item = ParsedItem::parse_with(text, &sample_bases());
    assert_eq!(item.name_prefix, "Name Prefix ");
    assert_eq!(item.name_suffix, " -> +50 ignite chance");
    assert_eq!(item.base_name.as_deref(), Some("Iron Gauntlets"));
    assert_eq!(item.explicit_mods.len(), 1);
    assert_eq!(item.explicit_mods[0].text, "+50% chance to Ignite");
}

#[test]
fn multiple_bases_follow_selected_variant() {
    let text = |variant: u32| {
        format!(
            "Ashcaller\nSelected Variant: {variant}\n{{variant:1,2,3}}Quartz Wand\n\
             {{variant:4}}Carved Wand\n"
        )
    };
    let options = sample_bases();
    assert_eq!(
        ParsedItem::parse_with(&text(3), &options)
            .base_name
            .as_deref(),
        Some("Quartz Wand")
    );
    assert_eq!(
        ParsedItem::parse_with(&text(4), &options)
            .base_name
            .as_deref(),
        Some("Carved Wand")
    );
}

#[test]
fn base_data_sets_requirements_sockets_and_quality() {
    let options = sample_bases();
    let item = ParsedItem::parse_with(&raw("", "Plate Vest"), &options);
    assert_eq!((item.str_req, item.dex_req, item.int_req), (20, 10, 10));
    assert_eq!(item.level_req, Some(5));
    assert_eq!(item.sockets.len(), 1);
    assert_eq!(item.sockets[0].sockets, vec![R; 6]);
    assert_eq!(item.quality, Some(0));
    // Socketed gems inflate in-game requirements. The base values win.
    let item = ParsedItem::parse_with(&raw("Sockets: R-R\nStr: 99", "Plate Vest"), &options);
    assert_eq!(item.str_req, 20);
    let pasted = ParseOptions {
        high_quality: true,
        ..options
    };
    assert_eq!(
        ParsedItem::parse_with(&raw("", "Plate Vest"), &pasted).quality,
        Some(20)
    );
}

#[test]
fn text_sanitising_and_markup() {
    let item = parse("Item Level: 5\n\u{2013}\u{2013}\n[Armour|Armour Rating]: 5");
    assert_eq!(item.item_level, Some(5));
    let item = ParsedItem::parse("Rarity: Rare\n<b>Fancy Name</b>\nPlate Vest\n");
    assert_eq!(item.title.as_deref(), Some("Fancy Name"));
}
