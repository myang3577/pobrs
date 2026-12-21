//! Unit and synthetic-install tests for keyword extraction, cleanup, alias rules, and row skips.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use pob_core::Game;
use pob_game_files::testing::{Layout, datc64, temp_dir, write_install};
use pob_game_files::{ColumnType, DatColumn, GameFiles, SpecSchema, Value};

use super::aliases::AliasCollector;
use super::cleanup::clean_description;
use super::{ExtractedKeywords, KeywordEntry, extract_keywords_from_files};
use crate::extract::descriptions::csd::csd_folder;
use crate::extract::tables::{encode_utf16_le, table_folder, test_dat_col};

fn col(name: &str, ty: ColumnType) -> DatColumn {
    test_dat_col(name, ty, false)
}

fn kw(name: &str, description: &str) -> KeywordEntry {
    KeywordEntry {
        name: name.to_owned(),
        description: description.to_owned(),
    }
}

fn kp_text_row(id: &str, name: &str, desc: &str) -> Vec<Value> {
    vec![
        Value::String(id.to_owned()),
        Value::String(name.to_owned()),
        Value::String(desc.to_owned()),
        Value::String(String::new()),
        Value::String(String::new()),
        Value::Key(None),
        Value::Key(None),
    ]
}

fn kp_ref_row(id: &str, item_ref: Option<usize>, mod_ref: Option<usize>) -> Vec<Value> {
    vec![
        Value::String(id.to_owned()),
        Value::String(String::new()),
        Value::String(String::new()),
        Value::String(String::new()),
        Value::String(String::new()),
        Value::Key(item_ref),
        Value::Key(mod_ref),
    ]
}

#[test]
fn cleans_line_endings_icons_nested_tags_and_brackets() {
    let exported = BTreeSet::from([
        "Ailments".to_owned(),
        "Chill".to_owned(),
        "Contributes".to_owned(),
        "DamageTypes".to_owned(),
        "Fire".to_owned(),
        "Shock".to_owned(),
    ]);

    let ignite = "Ignite is an [Ailments|Ailment] dealing [Fire] damage.\r\n\r\nSee [MissingId|Fallback Label] and [UnexportedPlain].\rLast line.";
    assert_eq!(
        clean_description(ignite, &exported),
        "Ignite is an [Ailments|Ailment] dealing [Fire] damage.\n\nSee Fallback Label and UnexportedPlain.\nLast line."
    );

    let rune = "<<ExpedRuneTempest>><rgb(219,217,206)>{Tempest Rune}\r\n\
                <font:'fontin'>{<italic>{<rgb(110,87,66)>{Monsters gain:}}}\r\n\
                <rgb(135,134,253)>{[DamageTypes|All Damage] [Contributes|contributes] to [Shock] and [Chill]}";
    assert_eq!(
        clean_description(rune, &exported),
        "Tempest Rune\nMonsters gain:\n[DamageTypes|All Damage] [Contributes|contributes] to [Shock] and [Chill]"
    );
}

#[test]
fn resolves_ambiguous_aliases_by_player_link_frequency() {
    let keywords = BTreeMap::from([
        ("Armour".to_owned(), kw("Armour Rating", "Reduces hits.")),
        ("ItemArmour".to_owned(), kw("Item Armour", "Local armour.")),
        ("Empowered".to_owned(), kw("Empowered Skills", "Empowered.")),
        (
            "MonsterMinionStrongerMinions1".to_owned(),
            kw("Empowered", "Monster buff."),
        ),
        ("Enraged".to_owned(), kw("Enraged", "Player rage buff.")),
        (
            "MonsterPeriodicEnrage2".to_owned(),
            kw("Enraged", "Monster rage buff."),
        ),
    ]);

    let mut collector = AliasCollector::default();
    collector.record_canonical_names(&keywords);

    // Neither keyword has canonical name "Armour", so 5 player links beat 2.
    for _ in 0..5 {
        collector.record_link("Armour", "Armour", true);
    }
    for _ in 0..2 {
        collector.record_link("ItemArmour", "Armour", true);
    }

    // Player-facing links beat both a monster canonical name and monster .csd links.
    collector.record_link("Empowered", "Empowered", true);
    collector.record_link("Empowered", "Empowered", true);
    for _ in 0..10 {
        collector.record_link("MonsterMinionStrongerMinions1", "Empowered", false);
    }

    let built = collector.build();
    assert_eq!(
        built.aliases.get("armour").map(String::as_str),
        Some("Armour")
    );
    assert_eq!(
        built.aliases.get("empowered").map(String::as_str),
        Some("Empowered")
    );
    // Zero-link canonical-name tie prefers the non-Monster keyword ID.
    assert_eq!(
        built.aliases.get("enraged").map(String::as_str),
        Some("Enraged")
    );
}

#[test]
fn exact_canonical_name_wins_before_link_counts() {
    let keywords = BTreeMap::from([
        ("Leech".to_owned(), kw("Leech", "General leech.")),
        ("LifeLeech".to_owned(), kw("Life Leech", "Recovers life.")),
        ("ManaLeech".to_owned(), kw("Mana Leech", "Recovers mana.")),
        (
            "PlayerPossessed".to_owned(),
            kw("Possessed", "Player possession."),
        ),
        (
            "SpiritPossessed".to_owned(),
            kw("Possessed", "Spirit possession."),
        ),
        (
            "EnragedSkills".to_owned(),
            kw("Enraged Skills", "Player rage skill."),
        ),
        (
            "MonsterPeriodicEnrage2".to_owned(),
            kw("Enraged", "Monster rage buff."),
        ),
    ]);

    let mut collector = AliasCollector::default();
    collector.record_canonical_names(&keywords);

    // Even with many player links on LifeLeech / ManaLeech, exact canonical Name "Leech" wins.
    for _ in 0..10 {
        collector.record_link("LifeLeech", "Leech", true);
    }
    for _ in 0..5 {
        collector.record_link("ManaLeech", "Leech", true);
    }

    // When two player keywords share the same canonical Name, link counts still decide.
    collector.record_link("PlayerPossessed", "Possessed", true);
    for _ in 0..4 {
        collector.record_link("SpiritPossessed", "Possessed", true);
    }

    // Non-player keywords do not claim canonical-name precedence even when player-linked.
    collector.record_link("MonsterPeriodicEnrage2", "Enraged", true);
    for _ in 0..3 {
        collector.record_link("EnragedSkills", "Enraged", true);
    }

    let built = collector.build();
    assert_eq!(
        built.aliases.get("leech").map(String::as_str),
        Some("Leech")
    );
    assert_eq!(
        built.aliases.get("possessed").map(String::as_str),
        Some("SpiritPossessed")
    );
    assert_eq!(
        built.aliases.get("enraged").map(String::as_str),
        Some("EnragedSkills")
    );
}

#[test]
fn non_player_keywords_only_emit_player_linked_aliases() {
    let keywords = BTreeMap::from([
        (
            "AreaOfEffect".to_owned(),
            kw("Area of Effect", "Size of an area."),
        ),
        (
            "MonsterAreaOfEffect1".to_owned(),
            kw(
                "Increased Area of Effect",
                "Monster has 100% Increased Area of Effect.",
            ),
        ),
        (
            "ConquerorsEndurance".to_owned(),
            kw("Endurance", "50% more Life."),
        ),
        (
            "MonsterRarity".to_owned(),
            kw("Monster Rarity", "Monster rarity rules."),
        ),
        (
            "MonsterModifiers".to_owned(),
            kw("Monster Modifiers", "Modifiers on monsters."),
        ),
    ]);

    let mut collector = AliasCollector::default();
    collector.record_canonical_names(&keywords);
    // Monster-only links do not qualify a non-player keyword for an alias.
    collector.record_link("MonsterAreaOfEffect1", "Increased Area of Effect", false);
    collector.record_link("MonsterAreaOfEffect1", "Area of Effect", false);
    // Player-facing links allow player-referenced monster concepts to keep those linked aliases.
    collector.record_link("MonsterRarity", "Monster Rarity", true);
    collector.record_link("MonsterModifiers", "Monster Modifiers", true);
    collector.record_link("MonsterModifiers", "Modifiers", true);

    let built = collector.build();
    assert_eq!(
        built.aliases.get("area of effect").map(String::as_str),
        Some("AreaOfEffect")
    );
    assert!(!built.aliases.contains_key("increased area of effect"));
    assert!(!built.aliases.contains_key("endurance"));
    assert_eq!(
        built.aliases.get("monster rarity").map(String::as_str),
        Some("MonsterRarity")
    );
    assert_eq!(
        built.aliases.get("monster modifiers").map(String::as_str),
        Some("MonsterModifiers")
    );
    assert!(!built.aliases.contains_key("modifiers"));
}

#[test]
fn drops_generic_and_placeholder_aliases() {
    let keywords = BTreeMap::from([
        ("Hit".to_owned(), kw("Hit Damage", "Direct damage.")),
        ("SkillSpeed".to_owned(), kw("Skill Speed", "Speed.")),
        (
            "InflictWeakness".to_owned(),
            kw("Inflicting Weakness", "Applies a weakness."),
        ),
        (
            "DetonationTime".to_owned(),
            kw("Detonation Time", "Detonates after a delay."),
        ),
        (
            "Charges".to_owned(),
            kw("Charges", "Endurance, Frenzy, Power."),
        ),
        (
            "Consume".to_owned(),
            kw("Effect Consumption", "Consuming effects on enemies."),
        ),
        (
            "Conversion".to_owned(),
            kw("Damage Conversion", "Converts damage."),
        ),
        ("Affinity".to_owned(), kw("Affinity", "Trinity buff.")),
        ("Boosted".to_owned(), kw("Boosted", "Boosted skills.")),
        ("LifeLeech".to_owned(), kw("Life Leech", "Recovers life.")),
        ("ManaLeech".to_owned(), kw("Mana Leech", "Recovers mana.")),
    ]);

    let mut collector = AliasCollector::default();
    collector.record_canonical_names(&keywords);
    collector.record_link("Hit", "Damage", true);
    collector.record_link("SkillSpeed", "Skill", true);
    collector.record_link("InflictWeakness", "Inflicted", true);
    collector.record_link("InflictWeakness", "Inflicts", true);
    collector.record_link("DetonationTime", "detonate", true);
    collector.record_link("LifeLeech", "leeched", true);
    collector.record_link("ManaLeech", "leeches", true);
    collector.record_link("Consume", "Consume", true);
    collector.record_link("Conversion", "Convert", true);
    collector.record_link("Hit", "break {0}% of armour", true);
    collector.record_link("Hit", "Hits", true);

    let built = collector.build();
    assert_eq!(built.aliases.get("hits").map(String::as_str), Some("Hit"));
    assert_eq!(
        built.aliases.get("hit damage").map(String::as_str),
        Some("Hit")
    );
    assert_eq!(
        built.aliases.get("inflicting weakness").map(String::as_str),
        Some("InflictWeakness")
    );
    // Restored general-definition single words stay in aliases.
    assert_eq!(
        built.aliases.get("charges").map(String::as_str),
        Some("Charges")
    );
    assert_eq!(
        built.aliases.get("consume").map(String::as_str),
        Some("Consume")
    );
    assert_eq!(
        built.aliases.get("convert").map(String::as_str),
        Some("Conversion")
    );
    assert_eq!(
        built.aliases.get("affinity").map(String::as_str),
        Some("Affinity")
    );
    assert_eq!(
        built.aliases.get("boosted").map(String::as_str),
        Some("Boosted")
    );
    assert!(!built.aliases.contains_key("damage"));
    assert!(!built.aliases.contains_key("skill"));
    assert!(!built.aliases.contains_key("inflicted"));
    assert!(!built.aliases.contains_key("inflicts"));
    assert!(!built.aliases.contains_key("detonate"));
    assert!(!built.aliases.contains_key("leeched"));
    assert!(!built.aliases.contains_key("leeches"));
    assert!(!built.aliases.contains_key("break {0}% of armour"));
    assert_eq!(
        built.dropped_labels,
        vec![
            "break {0}% of armour".to_owned(),
            "damage".to_owned(),
            "detonate".to_owned(),
            "inflicted".to_owned(),
            "inflicts".to_owned(),
            "leeched".to_owned(),
            "leeches".to_owned(),
            "skill".to_owned(),
        ]
    );
}

fn synthetic_kp_rows() -> Vec<Vec<Value>> {
    vec![
        kp_text_row(
            "Ignite",
            "Ignite",
            "Deals [Fire] damage.\r\nSee [ChaosOrb|Chaos Orb] and [MonsterRarity|Monster Rarity].",
        ),
        kp_text_row("Fire", "Fire Damage", "Elemental fire."),
        kp_text_row(
            "MonsterAreaOfEffect1",
            "Increased Area of Effect",
            "Monster has 100% Increased Area of Effect.",
        ),
        kp_text_row("MonsterRarity", "Monster Rarity", "Monster rarity rules."),
        kp_text_row("Test", "Test", "Test row."),
        kp_text_row("DNTInternal", "Internal", "Should skip by id."),
        kp_text_row("OversoulRounds", "[DNT] Oversoul", "Should skip by name."),
        kp_text_row("ChargedSparks", "Charged Sparks", "[DNT-UNUSED] Skip desc."),
        kp_text_row("Str", "Str", ""),
        kp_text_row("NamelessMonster", "", "Missing display name."),
        kp_ref_row("ChaosOrb", Some(0), None),
        kp_ref_row("CraftedMod", None, Some(0)),
    ]
}

fn extract_synthetic_keywords() -> Result<ExtractedKeywords, String> {
    let kp_cols = [
        col("Id", ColumnType::String),
        col("Name", ColumnType::String),
        col("Description", ColumnType::String),
        col("", ColumnType::String),
        col("", ColumnType::String),
        col("ItemReference", ColumnType::Key),
        col("ModReference", ColumnType::Key),
    ];
    let desc_cols = [col("Description", ColumnType::String)];
    let name_cols = [col("Name", ColumnType::String)];

    let csd_text = "\
description
\t1 ignite_stat
\t1
\t\t# \"{0}% chance to [Ignite|Ignite]\"
\tlang \"French\"
\t1
\t\t# \"{0}% de chance d'[Ignite|Enflammer]\"
";
    let folder = table_folder(Game::Poe2);
    let csd_dir = csd_folder(Game::Poe2);
    let owned = [
        (
            format!("{folder}/KeywordPopups.datc64"),
            datc64(&kp_cols, &synthetic_kp_rows())?,
        ),
        (
            format!("{folder}/ActiveSkills.datc64"),
            datc64(
                &desc_cols,
                &[vec![Value::String(
                    "Causes [Ignite|Ignited] enemies to burn.".to_owned(),
                )]],
            )?,
        ),
        (
            format!("{folder}/GemEffects.datc64"),
            datc64(
                &desc_cols,
                &[vec![Value::String(
                    "Deals [Fire|damage] and [Ignite|Ignites] targets.".to_owned(),
                )]],
            )?,
        ),
        (
            format!("{folder}/GemTags.datc64"),
            datc64(&name_cols, &[vec![Value::String("[Fire]".to_owned())]])?,
        ),
        (
            format!("{csd_dir}stat_descriptions.csd"),
            encode_utf16_le(csd_text),
        ),
    ];
    let schema = SpecSchema::from_tables(&[
        ("KeywordPopups", &kp_cols),
        ("ActiveSkills", &desc_cols),
        ("GemEffects", &desc_cols),
        ("GemTags", &name_cols),
    ]);
    let refs: Vec<(&str, &[u8])> = owned
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();

    let dir = temp_dir("keywords-synth").map_err(|err| err.to_string())?;
    write_install(&dir, Layout::Folder, &refs).map_err(|err| err.to_string())?;
    let files = GameFiles::open(&dir).map_err(|err| err.to_string())?;
    let extracted = extract_keywords_from_files(&files, &schema, Game::Poe2, 334_416)?;
    let _ = fs::remove_dir_all(&dir);
    Ok(extracted)
}

#[test]
fn extracts_from_synthetic_install_and_skips_non_text_and_dnt_rows() -> Result<(), String> {
    let extracted = extract_synthetic_keywords()?;

    assert_eq!(extracted.export.game, Game::Poe2);
    assert_eq!(extracted.export.client_build, 334_416);
    assert_eq!(extracted.skipped_row_count, 8);
    assert_eq!(
        extracted.export.keywords.keys().collect::<Vec<_>>(),
        vec!["Fire", "Ignite", "MonsterAreaOfEffect1", "MonsterRarity"]
    );
    assert_eq!(
        extracted.export.keywords["Ignite"].description,
        "Deals [Fire] damage.\nSee Chaos Orb and [MonsterRarity|Monster Rarity]."
    );
    assert_eq!(
        extracted.export.aliases.get("ignited").map(String::as_str),
        Some("Ignite")
    );
    assert_eq!(
        extracted.export.aliases.get("ignites").map(String::as_str),
        Some("Ignite")
    );
    assert_eq!(
        extracted.export.aliases.get("fire").map(String::as_str),
        Some("Fire")
    );
    assert_eq!(
        extracted
            .export
            .aliases
            .get("monster rarity")
            .map(String::as_str),
        Some("MonsterRarity")
    );
    assert!(
        !extracted
            .export
            .aliases
            .contains_key("increased area of effect")
    );
    assert!(!extracted.export.aliases.contains_key("enflammer"));
    assert!(!extracted.export.aliases.contains_key("damage"));
    assert_eq!(extracted.dropped_labels, vec!["damage".to_owned()]);
    Ok(())
}
