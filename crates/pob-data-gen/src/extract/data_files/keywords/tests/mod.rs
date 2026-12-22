//! Unit and synthetic-install tests for keyword extraction, cleanup, and row skips.

mod aliases;

use std::collections::BTreeSet;
use std::fs;

use pob_core::Game;
use pob_game_files::testing::{Layout, datc64, temp_dir, write_install};
use pob_game_files::{ColumnType, DatColumn, GameFiles, SpecSchema, Value};

use super::cleanup::clean_description;
use super::{ExtractedKeywords, extract_keywords_from_files};
use crate::extract::descriptions::csd::csd_folder;
use crate::extract::tables::{encode_utf16_le, table_folder, test_dat_col};

fn col(name: &str, ty: ColumnType) -> DatColumn {
    test_dat_col(name, ty, false)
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
