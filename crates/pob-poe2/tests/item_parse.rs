//! Item parser tests, ported from `TestItemParse_spec.lua` and real `PoE` 2 builds.

#[path = "common/item.rs"]
mod common_item;
#[path = "common/parser.rs"]
mod common_parser;

use pob_data_gen::game_data::GameDataBundle;
use pob_poe2::item::{ItemState, LineFlag, Rarity, parse_item_with_data};
use pob_poe2::mod_parser::ModParser;
use serde_json::json;

use common_item::parse_item;

fn parser() -> &'static ModParser {
    common_parser::shipped_parser()
}

/// Wraps `body` in a rare item header, like `raw` in the upstream spec.
fn raw(body: &str, base: &str) -> String {
    format!("Rarity: Rare\nName\n{base}\n{body}")
}

fn rare(body: &str) -> pob_poe2::item::Item {
    parse_item(&raw(body, "Arcane Raiment"))
}

#[test]
fn parses_rarity() {
    assert_eq!(parse_item("Rarity: Normal\nRing").rarity, Rarity::Normal);
    assert_eq!(parse_item("Rarity: Magic\nRing").rarity, Rarity::Magic);
    assert_eq!(parse_item("Rarity: Rare\nName\nRing").rarity, Rarity::Rare);
    assert_eq!(
        parse_item("Rarity: Unique\nName\nRing").rarity,
        Rarity::Unique
    );
}

#[test]
fn parses_title_and_base() {
    let item = parse_item("Rarity: Rare\nPhoenix Paw\nFurtive Wraps\n");
    assert_eq!(item.name, "Phoenix Paw");
    assert_eq!(item.base_name.as_deref(), Some("Furtive Wraps"));
}

#[test]
fn normal_item_name_is_base() {
    let item = parse_item("Rarity: Normal\nRing");
    assert_eq!(item.base_name.as_deref(), Some("Ring"));
    assert_eq!(parse_item("Rarity: Magic\nRing").base_name, None);
}

#[test]
fn parses_item_class_and_in_game_header() {
    let item = parse_item(
        "Item Class: Bows\nRarity: Rare\nDoom Song\nWarmonger Bow\n--------\nQuality: +20% (augmented)\n\
         Physical Damage: 40-90 (augmented)\nElemental Damage: 10-20 (augmented), 5-9\n\
         Critical Hit Chance: 5.00%\nAttacks per Second: 1.25\n--------\n\
         Requires: Level 77, 100 (augmented) Dex\n--------\nSockets: S S\n--------\nItem Level: 80\n--------\n\
         +25% to Critical Damage Bonus\n",
    );
    assert_eq!(item.item_class.as_deref(), Some("Bows"));
    assert_eq!(item.quality, Some(20.0));
    assert_eq!(item.weapon.physical, Some((40.0, 90.0)));
    assert_eq!(item.weapon.elemental, vec![(10.0, 20.0), (5.0, 9.0)]);
    assert_eq!(item.weapon.crit_chance, Some(5.0));
    assert_eq!(item.weapon.attacks_per_second, Some(1.25));
    assert_eq!(item.requirements.level, 77);
    assert_eq!(item.requirements.dexterity, 100);
    assert_eq!(item.sockets, 2);
    assert_eq!(item.item_level, Some(80));
    assert_eq!(item.explicit_lines.len(), 1);
}

#[test]
fn parses_unique_id_and_ignores_it_as_a_mod() {
    let item = parse_item(
        "Rarity: Unique\nEvergrasping Ring\nPearl Ring\nUnique ID: 5d96bc92\nItem Level: 66\nLevelReq: 32\n\
         @IMPL_COUNT@: 1\n7% increased Cast Speed\n+91 to maximum Mana\n\
         Allies in your Presence Gain 22% of Damage as Extra Chaos Damage\n\
         Enemies in your Presence Gain 8% of Damage as Extra Chaos Damage\n",
    );
    assert_eq!(item.unique_id.as_deref(), Some("5d96bc92"));
    assert_eq!(item.implicit_lines.len(), 1);
    assert_eq!(item.explicit_lines.len(), 3);
}

#[test]
fn parses_simple_specs() {
    assert_eq!(rare("Item Level: 10").item_level, Some(10));
    assert_eq!(rare("Quality: 10").quality, Some(10.0));
    assert_eq!(rare("Quality: +12% (augmented)").quality, Some(12.0));
    assert_eq!(rare("Requires Level 10").requirements.level, 10);
    assert_eq!(rare("Level: 10").requirements.level, 10);
    assert_eq!(rare("LevelReq: 10").requirements.level, 10);
    assert_eq!(
        rare("Requires Class Witch").class_restriction.as_deref(),
        Some("Witch")
    );
    assert_eq!(
        rare("Class:: Witch").class_restriction.as_deref(),
        Some("Witch")
    );
    assert_eq!(
        rare("League: Dawn of the Hunt").league.as_deref(),
        Some("Dawn of the Hunt")
    );
}

#[test]
fn parses_defenses_spirit_charms_and_block() {
    let item = rare(
        "Armour: 25\nEvasion Rating: 35\nEnergy Shield: 15\nRunic Ward: 180\nBlock Chance: 25%",
    );
    assert_eq!(item.defenses.armor, Some(25.0));
    assert_eq!(item.defenses.evasion, Some(35.0));
    assert_eq!(item.defenses.energy_shield, Some(15.0));
    assert_eq!(item.defenses.ward, Some(180.0));
    assert_eq!(item.block_chance, Some(25.0));
    let item = rare("Spirit: 100\nCharm Slots: 2");
    assert_eq!(item.spirit, Some(100.0));
    assert_eq!(item.charm_slots, Some(2));
}

#[test]
fn parses_prefix_and_suffix() {
    let item = rare(
        "Prefix: {range:0.1}IncreasedLife1\nSuffix: {range:0.2}ColdResist1\nPrefix: None\nSuffix: {fractured}Plain",
    );
    assert_eq!(item.prefixes[0].mod_id, "IncreasedLife1");
    assert_eq!(item.prefixes[0].range, Some(0.1));
    assert_eq!(item.suffixes[0].mod_id, "ColdResist1");
    assert_eq!(item.suffixes[0].range, Some(0.2));
    assert_eq!(item.prefixes[1].mod_id, "None");
    assert_eq!(item.prefixes[1].range, None);
    assert!(item.suffixes[1].fractured);
    assert_eq!(item.suffixes[1].range, Some(0.5));
}

#[test]
fn splits_implicit_from_explicit() {
    let item = rare("@IMPL_COUNT@: 2\n+8 to Strength\n+10 to Intelligence\n+12 to Dexterity");
    assert_eq!(item.implicit_lines.len(), 2);
    assert_eq!(item.implicit_lines[0].line, "+8 to Strength");
    assert_eq!(item.implicit_lines[1].line, "+10 to Intelligence");
    assert_eq!(item.explicit_lines.len(), 1);
    assert_eq!(item.explicit_lines[0].line, "+12 to Dexterity");
}

#[test]
fn parses_state_markers() {
    assert!(rare("Mirrored").is(ItemState::Mirrored));
    assert!(rare("Corrupted").is(ItemState::Corrupted));
    assert!(rare("Twice Corrupted").is(ItemState::DoubleCorrupted));
    assert!(rare("Sanctified").is(ItemState::Sanctified));
    assert!(rare("Crafted: true").is(ItemState::Crafted));
    assert!(
        rare("Leech 6.61% of Physical Attack Damage as Mana (fractured)").is(ItemState::Fractured)
    );
    assert!(rare("Adds 36 to 48 Fire Damage (desecrated)").is(ItemState::Desecrated));
    assert!(rare("{mutated}+8 to Strength").is(ItemState::Mutated));
}

#[test]
fn parses_line_annotations() {
    let item = rare("{tags:life,physical_damage}+8 to Strength");
    assert_eq!(item.explicit_lines[0].tags, ["life", "physical_damage"]);
    let item = rare("{range:0.8}+(8-12) to Strength");
    assert_eq!(item.explicit_lines[0].range, Some(0.8));
    assert_eq!(item.explicit_lines[0].text(), "+11 to Strength");
    assert!(rare("{custom}+8 to Strength").explicit_lines[0].has(LineFlag::Custom));
    assert!(rare("{crafted}+8 to Strength").explicit_lines[0].has(LineFlag::Crafted));
    assert!(rare("{fractured}+8 to Strength").explicit_lines[0].has(LineFlag::Fractured));
}

#[test]
fn parses_enchant_and_implicit_suffix_markers() {
    let item = rare("+8 to Strength (enchant)");
    assert_eq!(item.enchant_lines.len(), 1);
    assert_eq!(item.enchant_lines[0].line, "+8 to Strength");
    assert!(item.enchant_lines[0].has(LineFlag::Enchant));
    assert_eq!(rare("+8 to Strength (implicit)").implicit_lines.len(), 1);
}

#[test]
fn parses_runes_and_soul_cores() {
    let item = parse_item(
        "Rarity: RARE\nNew Item\nWarmonger Bow\nCrafted: true\nQuality: 20\nSockets: S S S S\n\
         Rune: Countess Seske's Rune of Archery\nRune: Soul Core of Ticaba\nRune: None\nRune: None\n\
         LevelReq: 77\n@IMPL_COUNT@: 3\n\
         {enchant}{rune}Bonded: 20% increased Projectile Speed\n{enchant}{rune}+5% to Critical Damage Bonus\n\
         {enchant}{rune}Bow Attacks fire an additional Arrow\n168% increased Physical Damage\n\
         {tags:attack}{custom}+2 to Level of all Attack Skills\n",
    );
    assert_eq!(item.sockets, 4);
    assert_eq!(
        item.runes,
        [
            "Countess Seske's Rune of Archery",
            "Soul Core of Ticaba",
            "None",
            "None"
        ]
    );
    // The bonded display line is dropped, like upstream.
    assert_eq!(item.rune_lines.len(), 2);
    assert!(item.rune_lines[0].has(LineFlag::Enchant));
    assert_eq!(item.implicit_lines, [] as [pob_poe2::item::ModLine; 0]);
    assert_eq!(item.explicit_lines.len(), 2);
}

#[test]
fn filters_variants_and_defaults_to_the_last() {
    let text = "Rarity: UNIQUE\nFrostbreath\nSlim Mace\nVariant: Pre 0.1.1\nVariant: Current\n\
                {variant:1}Adds (4-6) to (8-12) Physical Damage\n{variant:2}Adds (8-12) to (16-20) Physical Damage\n\
                {variant:2}+5% to Critical Hit Chance\nCulling Strike against Frozen Enemies\n";
    let item = parse_item(text);
    assert_eq!(item.variants, ["Pre 0.1.1", "Current"]);
    assert_eq!(item.selected_variant, Some(2));
    let active = item.active_lines();
    assert_eq!(active.len(), 3);
    assert!(active[0].line.starts_with("Adds (8-12)"));
    let first = parse_item(&text.replace(
        "Variant: Current\n",
        "Variant: Current\nSelected Variant: 1\n",
    ));
    assert_eq!(first.active_lines().len(), 2);
}

#[test]
fn handles_multi_variant_lines_and_old_variant_names() {
    let item = parse_item(
        "Rarity: UNIQUE\nFrom Nothing\nDiamond\nVariant: {1}Ancestral Bond\nVariant: Avatar of Fire\n\
         Selected Variant: 2\n@IMPL_COUNT@: 0\n{variant:2,34}Passives in radius of Avatar of Fire\n\
         {variant:1}Passives in radius of Ancestral Bond\nCorrupted\n",
    );
    assert_eq!(item.variants, ["Ancestral Bond", "Avatar of Fire"]);
    let active = item.active_lines();
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].line, "Passives in radius of Avatar of Fire");
    assert!(item.is(ItemState::Corrupted));
}

#[test]
fn skips_reminder_text_and_advanced_headers() {
    let item = parse_item(
        "Rarity: Rare\nName\nBase\n(A reminder that spans\nseveral lines)\n{ Prefix Modifier \"X\" (Tier: 1) }\n+8 to Strength\n",
    );
    assert_eq!(item.explicit_lines.len(), 1);
}

/// The joined line keeps the line break, as upstream does (`Item.lua:1266`).
#[test]
fn joins_a_wrapped_mod_line_with_the_next_line() {
    let item = rare("+20 to maximum\nLife\n+10% to Fire Resistance\n+5% to Cold Resistance");
    let texts: Vec<&str> = item
        .explicit_lines
        .iter()
        .map(|l| l.line.as_str())
        .collect();
    assert_eq!(
        texts,
        [
            "+20 to maximum\nLife",
            "+10% to Fire Resistance",
            "+5% to Cold Resistance"
        ]
    );
}

#[test]
fn does_not_join_a_line_that_parses_alone() {
    let item = rare("+10% to Fire Resistance\n+5% to Cold Resistance");
    assert_eq!(item.explicit_lines.len(), 2);
}

fn lines(lines: &[pob_poe2::item::ModLine]) -> Vec<&str> {
    lines.iter().map(|line| line.line.as_str()).collect()
}

#[test]
fn implicit_count_before_separator_is_not_a_mod() {
    let item = parse_item(
        "Rarity: Rare\nIron Beads\nGold Amulet\nItem Level: 60\n@IMPL_COUNT@: 1\n--------\n\
         +12 to Dexterity\n--------\n+30 to maximum Life\n--------\nFlavour.\n",
    );
    assert_eq!(lines(&item.implicit_lines), ["+12 to Dexterity"]);
    assert_eq!(lines(&item.explicit_lines), ["+30 to maximum Life"]);
}

#[test]
fn keeps_unparsed_lines_in_first_section_after_implicit_count() {
    let item = parse_item(
        "Rarity: Rare\nIron Beads\nGold Amulet\nItem Level: 60\n@IMPL_COUNT@: 0\n--------\n\
         +30 to maximum Life\nSome unsupported modifier text\n--------\nFlavour.\n",
    );
    assert_eq!(
        lines(&item.explicit_lines),
        ["+30 to maximum Life", "Some unsupported modifier text"]
    );
}

#[test]
fn drops_flavor_after_explicit_mods_without_separator_before_them() {
    let item = parse_item(
        "Rarity: Rare\nIron Beads\nGold Amulet\nItem Level: 60\n@IMPL_COUNT@: 0\n\
         +75 to maximum Life\n--------\n\"Flavour line\"",
    );
    assert_eq!(lines(&item.explicit_lines), ["+75 to maximum Life"]);
}

#[test]
fn unidentified_line_is_not_a_mod() {
    let item = parse_item(
        "Item Class: Rings\nRarity: Rare\nIron Ring\n--------\nItem Level: 80\n--------\n\
         Unidentified\n",
    );
    assert_eq!(item.base_name.as_deref(), Some("Iron Ring"));
    assert!(item.implicit_lines.is_empty() && item.explicit_lines.is_empty());
}

fn has_line_containing(lines: &[pob_poe2::item::ModLine], needle: &str) -> bool {
    lines.iter().any(|m| m.line.contains(needle))
}

fn has_line_anywhere(item: &pob_poe2::item::Item, needle: &str) -> bool {
    has_line_containing(&item.rune_lines, needle)
        || has_line_containing(&item.implicit_lines, needle)
        || has_line_containing(&item.explicit_lines, needle)
}

/// Game data with the base `Stoic Sceptre`, whose implicit grants Discipline.
fn stoic_scepter_data() -> Result<GameDataBundle, serde_json::Error> {
    serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "test", "gems": [], "skills": [],
        "bases": [{"implicit_mod_types": [], "name": "Stoic Sceptre", "item_type": "Sceptre",
            "tags": ["sceptre"], "implicit": "Grants Skill: Level (1-20) Discipline",
            "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
            "granted_skills_have_no_reservation": false}],
    })))
}

/// A pasted granted skill section keeps every `Grants Skill:` line in the implicits.
#[test]
fn keeps_unsupported_explicits_after_granted_skill_section() -> Result<(), serde_json::Error> {
    let data = stoic_scepter_data()?;
    let header = "\
Item Class: Sceptres
Rarity: Unique
Sylvan's Effigy
Stoic Sceptre
--------
Quality: +20% (augmented)
Spirit: 172 (augmented)
--------
Requires: Level 62, 12 Int
--------
Sockets: S S
--------
Item Level: 84
--------
Allies in your Presence deal 80% increased Damage (rune)
--------
Grants Skill: Level 19 Discipline
Grants Skill: Level 19 Azmerian Wolf
--------";
    let footer = "\
--------
Darkness howls through ancient bones, a wistful cry
on hollow winds. The moon listens. The pack gathers.
--------
Corrupted";
    let plain_body = "\
72% increased Spirit
Allies in your Presence Regenerate 95.7 Life per second
+9 to all Attributes
Companions deal 83% increased damage to your Marked targets
You can have any number of Companions of different types";
    let advanced_body = "\
{ Unique Modifier }
72(50-75)% increased Spirit
{ Unique Modifier — Life }
Allies in your Presence Regenerate 95.7(50-100) Life per second
{ Unique Modifier — Attribute }
+9(6-12) to all Attributes
{ Unique Modifier }
Companions deal 83(50-100)% increased damage to your Marked targets
{ Unique Modifier }
You can have any number of Companions of different types — Unscalable Value";
    for body in [plain_body, advanced_body] {
        let item = parse_item_with_data(&format!("{header}\n{body}\n{footer}"), &data, parser());
        assert!(has_line_containing(
            &item.explicit_lines,
            "You can have any number of Companions of different types"
        ));
        assert!(!has_line_anywhere(&item, "Darkness howls"));
        assert!(!has_line_anywhere(&item, "The moon listens"));
        assert_eq!(
            lines(&item.implicit_lines),
            [
                "Grants Skill: Level 19 Discipline",
                "Grants Skill: Level 19 Azmerian Wolf",
            ]
        );
        assert!(
            !item
                .explicit_lines
                .iter()
                .any(|m| m.line.contains("Azmerian Wolf"))
        );
    }
    Ok(())
}

fn rare_scepter_with_explicits(
    explicits: &str,
    trailer: &str,
) -> Result<pob_poe2::item::Item, serde_json::Error> {
    Ok(parse_item_with_data(
        &format!(
            "Item Class: Sceptres\nRarity: Rare\nDoom Song\nStoic Sceptre\n--------\n\
             Spirit: 100\n--------\nRequires: Level 62, 12 Int\n--------\nItem Level: 80\n\
             --------\nGrants Skill: Level 19 Discipline\n--------\n{explicits}\n--------\n\
             {trailer}"
        ),
        &stoic_scepter_data()?,
        parser(),
    ))
}

#[test]
fn scepter_with_only_supported_mods_after_granted_skill_section() -> Result<(), serde_json::Error> {
    let item =
        rare_scepter_with_explicits("+30 to Intelligence\n20% increased Spirit", "Corrupted")?;
    assert_eq!(
        lines(&item.implicit_lines),
        ["Grants Skill: Level 19 Discipline"]
    );
    assert_eq!(
        lines(&item.explicit_lines),
        ["+30 to Intelligence", "20% increased Spirit"]
    );
    Ok(())
}

#[test]
fn keeps_granted_skill_inside_explicit_block_explicit() -> Result<(), serde_json::Error> {
    let item = rare_scepter_with_explicits(
        "Grants Skill: Level 10 Fireball\n+30 to Intelligence\n\
         You can have any number of Companions of different types",
        "A line of flavour text",
    )?;
    assert_eq!(
        lines(&item.implicit_lines),
        ["Grants Skill: Level 19 Discipline"]
    );
    assert!(has_line_containing(
        &item.explicit_lines,
        "Grants Skill: Level 10 Fireball"
    ));
    assert!(has_line_containing(
        &item.explicit_lines,
        "+30 to Intelligence"
    ));
    assert!(has_line_containing(
        &item.explicit_lines,
        "You can have any number of Companions of different types"
    ));
    assert!(!has_line_anywhere(&item, "A line of flavour text"));
    Ok(())
}

#[test]
fn parses_affix_flags_and_multi_line_ranges() {
    let text = "Rarity: RARE\nDoom Band\nGold Ring\nCrafted: true\n\
                Prefix: {fractured}{desecrated}{range:0,0.833333}LocalIncreasedEnergyShieldAndLife4\n\
                Suffix: {crafted}{range:0.5}ColdResist1\n";
    let item = parse_item(text);
    assert_eq!(item.prefixes.len(), 1);
    assert!(item.prefixes[0].fractured);
    assert!(item.prefixes[0].desecrated);
    assert!(!item.prefixes[0].crafted);
    assert_eq!(item.prefixes[0].range, Some(0.0));
    assert_eq!(item.prefixes[0].ranges, [0.0, 0.833_333]);
    assert_eq!(
        item.prefixes[0].mod_id,
        "LocalIncreasedEnergyShieldAndLife4"
    );

    assert_eq!(item.suffixes.len(), 1);
    assert!(item.suffixes[0].crafted);
    assert!(!item.suffixes[0].fractured);
    assert_eq!(item.suffixes[0].range, Some(0.5));
}

#[test]
fn strips_ellipsis_from_affinity_lines() {
    let text = "Rarity: UNIQUE\nPale Sovereign's Demand\nDiamond\nImplicits: 0\n\
                Grants Moderate Agility Affinity(...) — Unscalable Value\n";
    let item = parse_item(text);
    assert_eq!(item.explicit_lines.len(), 1);
    assert_eq!(
        item.explicit_lines[0].line,
        "Grants Moderate Agility Affinity"
    );
    assert!(item.explicit_lines[0].has(LineFlag::Unscalable));
}

#[test]
fn infers_augment_sockets_when_no_sockets_line_is_present() {
    let inferred = parse_item(
        "Rarity: UNIQUE\nDarkness Enthroned\nFine Belt\nImplicits: 0\nHas 2 Augment Sockets\n",
    );
    assert_eq!(inferred.sockets, 2);
    assert_eq!(inferred.inferred_sockets, Some(2));

    let capped =
        parse_item("Rarity: UNIQUE\nTest Item\nFine Belt\nImplicits: 0\nHas 9 Augment Sockets\n");
    assert_eq!(capped.sockets, 6);
    assert_eq!(capped.inferred_sockets, Some(6));

    // Explicit Sockets line on imports is preserved even when the mod grants a different count.
    let explicit = parse_item(
        "Rarity: UNIQUE\nDarkness Enthroned\nFine Belt\nSockets: S\nImplicits: 0\n\
         Has 2 Augment Sockets\n",
    );
    assert_eq!(explicit.sockets, 1);
    assert_eq!(explicit.inferred_sockets, None);
}
