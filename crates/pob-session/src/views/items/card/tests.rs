use pob_core::item::card::{CardLine, CardLineKind, CardProperty, CardSection, ItemCard};
use pob_core::item::requirements::{CardRequirements, RequirementPart};
use pob_core::item::usage::CardUsageLine;

use super::{ItemArtRarity, ItemDisplay, ItemRarity, item_modifier_text, item_rarity};

const RARE: &str = "Rarity: RARE\nDoom Bite\nSteel Ring\nUnique ID: abc123\nItem Level: 84\n\
Quality: 20\nLevelReq: 60\nImplicits: 1\n+10 to Strength\n+50 to maximum Life\n\
{crafted}+12% to Fire Resistance\n{fractured}+20 to Dexterity\nCorrupted";

fn parse(raw: &str) -> ItemDisplay {
    ItemDisplay::parse(raw, None)
}

fn texts(mods: &[super::DisplayMod]) -> Vec<&str> {
    mods.iter().map(|m| m.text.as_str()).collect()
}

pub(super) fn requirements(item: &ItemDisplay) -> Vec<String> {
    item.requirements
        .iter()
        .map(RequirementPart::shown)
        .collect()
}

fn properties(item: &ItemDisplay) -> Vec<(&str, &str)> {
    item.properties
        .iter()
        .map(|p| (p.label.as_str(), p.value.as_str()))
        .collect()
}

#[test]
fn reads_rarity_name_and_base_type_of_a_rare_item() {
    let item = parse(RARE);
    assert_eq!(item.rarity, ItemRarity::Rare);
    assert_eq!(item.name, "Doom Bite");
    assert_eq!(item.base_type.as_deref(), Some("Steel Ring"));
}

#[test]
fn splits_implicit_and_explicit_mods_and_tags_crafted_and_fractured_ones() {
    let item = parse(RARE);
    assert_eq!(texts(&item.implicits), ["+10 to Strength"]);
    let explicits: Vec<_> = item
        .explicits
        .iter()
        .map(|m| (m.kind, m.text.as_str()))
        .collect();
    assert_eq!(
        explicits,
        [
            (CardLineKind::Explicit, "+50 to maximum Life"),
            (CardLineKind::Crafted, "+12% to Fire Resistance"),
            (CardLineKind::Fractured, "+20 to Dexterity"),
        ]
    );
}

#[test]
fn keeps_properties_and_requirements_and_hides_internal_lines() {
    let item = parse(RARE);
    assert_eq!(
        properties(&item),
        [("Item Level", "84"), ("Quality", "+20%")]
    );
    assert_eq!(requirements(&item), ["Level 60"]);
    assert_eq!(item.flags, ["Corrupted"]);
    assert!(!format!("{item:?}").contains("abc123"));
}

#[test]
fn reads_one_name_line_for_magic_and_normal_items() {
    let magic = parse("Rarity: MAGIC\nSteel Ring of Fire\n+10 to Strength");
    assert_eq!(magic.rarity, ItemRarity::Magic);
    assert_eq!(magic.name, "Steel Ring of Fire");
    assert_eq!(magic.base_type, None);
    assert_eq!(texts(&magic.explicits), ["+10 to Strength"]);
    let normal = parse("Rarity: NORMAL\nSteel Ring");
    assert_eq!(
        (normal.rarity, normal.name.as_str()),
        (ItemRarity::Normal, "Steel Ring")
    );
    let jewel = parse("Rarity: MAGIC\nVivid Cobalt Jewel of the Lynx\n+1 to all");
    assert_eq!(jewel.base_type, None);
}

#[test]
fn puts_enchant_lines_in_their_own_group_and_counts_them_as_implicits() {
    let item = parse(
        "Rarity: UNIQUE\nHeadhunter\nLeather Belt\nImplicits: 2\n{enchant}Enchanted\n\
         +25 to Strength\n+60 to maximum Life",
    );
    assert_eq!(texts(&item.enchants), ["Enchanted"]);
    assert_eq!(texts(&item.implicits), ["+25 to Strength"]);
    assert_eq!(texts(&item.explicits), ["+60 to maximum Life"]);
}

#[test]
fn shows_only_the_mods_of_the_selected_variant_the_last_one_by_default() {
    let lines = "Rarity: UNIQUE\nTest Belt\nLeather Belt\nVariant: Old\nVariant: New\n\
                 {variant:1}+1 Old\n{variant:2}+2 New\n{variant:1,2}+3 Both";
    assert_eq!(texts(&parse(lines).explicits), ["+2 New", "+3 Both"]);
    let first = parse(&format!("{lines}\nSelected Variant: 1"));
    assert_eq!(texts(&first.explicits), ["+1 Old", "+3 Both"]);
}

#[test]
fn reads_the_game_copy_style_with_separators_and_marker_suffixes() {
    let item = parse(
        "Item Class: Rings\nRarity: Rare\nDoom Bite\nSteel Ring\n--------\n\
         Requires Level 60, 50 Int\n--------\n+10 to Strength (implicit)\n--------\n\
         +50 to maximum Life\n+12% to Fire Resistance (crafted)",
    );
    assert_eq!(requirements(&item), ["Level 60", "50 Int"]);
    assert_eq!(texts(&item.implicits), ["+10 to Strength"]);
    let kinds: Vec<_> = item.explicits.iter().map(|m| m.kind).collect();
    assert_eq!(kinds, [CardLineKind::Explicit, CardLineKind::Crafted]);
    assert_eq!(item.explicits[1].text, "+12% to Fire Resistance");
}

#[test]
fn falls_back_to_a_normal_item_without_a_rarity_line() {
    let item = parse("Mystery\n+1 to all");
    assert_eq!(
        (item.rarity, item.name.as_str()),
        (ItemRarity::Normal, "Mystery")
    );
    assert_eq!(item_rarity("Mystery"), ItemRarity::Normal);
    assert_eq!(item_rarity("Rarity: Unique\nA\nB"), ItemRarity::Unique);
}

#[test]
fn surfaces_influences_catalyst_and_runes_while_hiding_internal_metadata() {
    let item = parse(
        "Rarity: RARE\nDoom Plate\nAstral Plate\nShaper Item\nElder Item\nSearing Exarch Item\n\
         Synthesised Item\nCatalyst: Fertile\nCatalystQuality: 20\nArmourBasePercentile: 0.85\n\
         EvasionBasePercentile: 0\nEnergyShieldBasePercentile: 0\nWardBasePercentile: 0\n\
         Cluster Jewel Skill: affliction_fire_damage\nCluster Jewel Node Count: 5\n\
         Memory Strands: 10\nIntangibility: 1\nVersion: 3.30\nRune: Iron Rune\nRune: None\n\
         Rune: Desert Rune\nSelected Version: 1\nBase Variant: 1\nSelected Base Variant: 1\n\
         Selected Variant Group: 1\nSelected Alt Variant Two: 2\nSelected Alt Variant Three: 3\n\
         Selected Alt Variant Four: 4\nSelected Alt Variant Five: 5\nSpirit: 100\n\
         Charm Slots: 2\nLimited to: 1\nImplicits: 0\n+50 to maximum Life\nTwice Corrupted",
    );
    assert_eq!(
        item.influences,
        ["Shaper", "Elder", "Searing Exarch", "Synthesised"]
    );
    assert_eq!(item.catalyst.as_deref(), Some("Fertile (+20%)"));
    assert_eq!(item.runes, ["Iron Rune", "Desert Rune"]);
    assert_eq!(
        properties(&item),
        [("Spirit", "100"), ("Charm Slots", "2"), ("Limited to", "1")]
    );
    assert_eq!(texts(&item.explicits), ["+50 to maximum Life"]);
    assert_eq!(item.flags, ["Twice Corrupted"]);
}

#[test]
fn detects_poe2_runic_base_names_desecrated_and_mutated_markers() {
    let item = parse(
        "Rarity: RARE\nGrim Knuckle\nRuneforged Titan Mitts\nImplicits: 0\n\
         {desecrated}+40 to maximum Life\n{mutated}+20% to Fire Resistance\nDesecrated Suffix",
    );
    assert!(item.is_runic);
    assert_eq!(item.badge_markers, ["Desecrated", "Mutated"]);
    assert_eq!(
        texts(&item.explicits),
        ["+40 to maximum Life", "+20% to Fire Resistance"]
    );
}

#[test]
fn detects_poe1_foil_foulborn_replica_vestigial_and_veiled_lines() {
    let item = parse(
        "Rarity: UNIQUE\nFoulborn Replica Eternity Shroud\nVestigial Blood Raiment\n\
         Foil Unique (Celestial Topaz)\nShaper Item\nImplicits: 0\n\
         {vestigial}+10 to Intelligence\nVeiled Prefix",
    );
    assert_eq!(item.art_rarity, ItemArtRarity::Foil);
    assert_eq!(item.rarity, ItemRarity::Unique);
    assert!(!item.is_runic);
    assert_eq!(
        item.badge_markers,
        ["Shaper", "Experimented", "Foulborn", "Vestigial", "Veiled"]
    );
    assert_eq!(texts(&item.explicits), ["+10 to Intelligence"]);
}

#[test]
fn maps_quality_descriptor_lines_to_catalyst_names() {
    for (line, expected) in [
        (
            "Quality (Attack Modifiers): +20% (augmented)",
            "Abrasive (+20%)",
        ),
        (
            "Quality (Life and Mana Modifiers): +15% (augmented)",
            "Fertile (+15%)",
        ),
        (
            "Quality (Resistance Modifiers): +20% (augmented)",
            "Prismatic (+20%)",
        ),
        ("Quality (Elemental Modifiers): +10%", "Turbulent (+10%)"),
        (
            "Quality (Elemental Damage Modifiers): +20% (augmented)",
            "Turbulent (+20%)",
        ),
        (
            "Quality (Physical and Chaos Modifiers): +10%",
            "Noxious (+10%)",
        ),
        (
            "Quality (Physical and Chaos Damage Modifiers): +20% (augmented)",
            "Noxious (+20%)",
        ),
    ] {
        let item = parse(&format!("Rarity: RARE\nDoom Bite\nSteel Ring\n{line}"));
        assert_eq!(item.catalyst.as_deref(), Some(expected), "{line}");
    }
}

#[test]
fn maps_each_exported_catalyst_quality_line_to_its_catalyst() {
    let data = pob_fixtures::complete_game_data(serde_json::json!({"game": "poe1"}));
    let catalysts: Vec<_> = data["catalysts"].as_array().into_iter().flatten().collect();
    assert_ne!(catalysts, [] as [&serde_json::Value; 0]);
    for catalyst in catalysts {
        let line = catalyst["quality_line"].as_str().unwrap_or_default();
        let name = catalyst["name"].as_str().unwrap_or_default();
        let item = parse(&format!(
            "Rarity: RARE\nDoom Bite\nSteel Ring\n{line}: +20% (augmented)"
        ));
        assert_eq!(
            item.catalyst.as_deref(),
            Some(format!("{name} (+20%)").as_str()),
            "{line}"
        );
    }
}

#[test]
fn gives_each_mod_the_index_of_its_line_in_the_item_text() {
    let item = parse(RARE);
    let lines: Vec<&str> = RARE.lines().collect();
    for m in item.implicits.iter().chain(&item.explicits) {
        let index = lines.iter().position(|line| line.ends_with(&m.text));
        assert_eq!(m.source, index, "{}", m.text);
    }
}

#[test]
fn lists_the_modifier_text_of_all_variants() {
    let raw = "Rarity: UNIQUE\nA\nB\nVariant: 1\nVariant: 2\n{variant:1}+1 Old\n{variant:2}+2 New";
    assert_eq!(item_modifier_text(raw), "+1 Old\n+2 New");
}

pub(super) const CARD_RAW: &str = "Rarity: RARE\nDoom Edge\nCorsair Sword\nQuality: 20\n\
Physical Damage: 1-2\nSockets: R-R\nLevelReq: 5\nImplicits: 0\n\
Adds (5-10) to (20-30) Physical Damage\nUnknown effect";

fn card_line(text: &str, range_text: &str, source: Option<usize>) -> CardLine {
    CardLine {
        section: CardSection::Explicit,
        kind: CardLineKind::Explicit,
        text: text.to_owned(),
        range_text: range_text.to_owned(),
        supported: true,
        disabled: false,
        source,
        note: None,
    }
}

pub(super) fn computed_card() -> ItemCard {
    ItemCard {
        properties: vec![
            CardProperty {
                label: "Physical Damage".to_owned(),
                value: "50-120 (110.5 DPS)".to_owned(),
                modified: true,
            },
            CardProperty {
                label: "Attacks per Second".to_owned(),
                value: "1.30".to_owned(),
                modified: false,
            },
        ],
        usage: vec![CardUsageLine {
            text: "Consumes 11 of 55 Charges on use".to_owned(),
            modified: true,
        }],
        requirements: CardRequirements {
            level: 58,
            attributes: [81.0, 0.0, 0.0],
            base_attributes: [81.0, 0.0, 0.0],
            class_attribute: 14.0,
        },
        lines: vec![
            card_line(
                "Adds 7 to 26 Physical Damage",
                "Adds (5-10) to (20-30) Physical Damage",
                Some(8),
            ),
            CardLine {
                supported: false,
                ..card_line("Unknown effect", "Unknown effect", Some(9))
            },
            CardLine {
                kind: CardLineKind::Rune,
                ..card_line("+12% to Fire Resistance", "+12% to Fire Resistance", None)
            },
        ],
        jewel_sockets: 0,
        ..ItemCard::default()
    }
}

#[test]
fn shows_computed_numbers_and_rolled_values_of_an_item_of_the_build() {
    let card = computed_card();
    let item = parse(CARD_RAW).with_card(Some(&card), false);
    assert_eq!(
        properties(&item),
        [
            ("Quality", "+20%"),
            ("Physical Damage", "50-120 (110.5 DPS)"),
            ("Attacks per Second", "1.30"),
            ("Sockets", "R-R"),
        ]
    );
    assert!(!item.properties[2].modified);
    assert_eq!(requirements(&item), ["Level 58", "81 Str"]);
    assert_eq!(item.usage[0].text, "Consumes 11 of 55 Charges on use");
    assert_eq!(item.explicits[0].text, "Adds 7 to 26 Physical Damage");
    assert!(!item.explicits[1].supported);
    assert_eq!(item.explicits[2].source, None);
}

#[test]
fn keeps_ranges_in_a_database_and_the_item_text_without_a_card() {
    let card = computed_card();
    let ranged = parse(CARD_RAW).with_card(Some(&card), true);
    assert_eq!(
        ranged.explicits[0].text,
        "Adds (5-10) to (20-30) Physical Damage"
    );
    let plain = parse(CARD_RAW).with_card(None, false);
    assert!(properties(&plain).contains(&("Physical Damage", "1-2")));
}
