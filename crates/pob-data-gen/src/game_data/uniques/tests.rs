//! Unit tests for the `data-src` unique, rare, viscera, and Foulborn builders.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;

use pob_core::Game;
use pob_core::mod_scalability::ModScalability;

use super::build::collect_uniques;
use super::foulborn::build_foulborn;
use super::mods::{ModEntry, ModsFile};
use super::rares::build_rares;
use super::text::{BaseIndex, UniqueSource, parse_item_blocks, sanitise_text};
use super::unique_parse::parse_unique;
use super::viscera::build_viscera;
use crate::game_data::{ArmorStats, BaseItemDef};

fn sample_base(name: &str, item_type: &str) -> Result<BaseItemDef, serde_json::Error> {
    serde_json::from_value(pob_fixtures::item_base(name, item_type, &[]))
}

fn temp_file(name: &str, content: &str) -> Result<PathBuf, std::io::Error> {
    let dir = env::temp_dir().join(format!("pob-data-gen-uniques-{}", std::process::id()));
    fs::create_dir_all(&dir)?;
    let path = dir.join(name);
    fs::write(&path, content)?;
    Ok(path)
}

#[test]
fn parses_item_blocks_skipping_comments_and_blank_lines() {
    let text = "# Header comment\n\nItem One\nBase A\nLine 1\n\n# Section\nItem Two\nBase B\n";
    let blocks = parse_item_blocks(text);
    assert_eq!(blocks, vec!["Item One\nBase A\nLine 1", "Item Two\nBase B"]);
}

#[test]
fn sanitises_accented_letters_and_markup() {
    assert_eq!(sanitise_text("Maelström Staff"), "Maelstrom Staff");
    assert_eq!(sanitise_text("Mjölner"), "Mjolner");
    assert_eq!(sanitise_text("Tag <ignored> Text"), "Tag  Text");
}

#[test]
fn parses_unique_metadata_and_attribute_requirements() -> Result<(), Box<dyn std::error::Error>> {
    let mut plate = sample_base("Astral Plate", "Body Armour")?;
    plate.req_level = 62;
    plate.req_str = 180;
    let mut robe = sample_base("Simple Robe", "Body Armour")?;
    robe.req_int = 17;
    let bases_vec = vec![plate, robe];
    let bases = BaseIndex::new(&bases_vec, &BTreeMap::new());

    let blunderbore = "\
Blunderbore
Astral Plate
League: Harvest
Source: Drops from boss
+(500-700) Strength Requirement
";
    let parsed = parse_unique(Game::Poe1, blunderbore, &bases)?;
    assert_eq!(parsed.name, "Blunderbore");
    assert_eq!(parsed.base_name, "Astral Plate");
    assert_eq!(parsed.league.as_deref(), Some("Harvest"));
    assert_eq!(parsed.source.as_deref(), Some("Drops from boss"));
    assert_eq!(parsed.req_level, 62);
    assert_eq!(parsed.req_str, 780);

    let tabula = "Tabula Rasa\nSimple Robe\nSockets: W-W-W-W-W-W\n";
    let u = parse_unique(Game::Poe1, tabula, &bases)?;
    assert_eq!((u.req_str, u.req_dex, u.req_int), (0, 0, 0));
    Ok(())
}

#[test]
fn discovers_unique_categories_in_bundle_order() -> Result<(), Box<dyn std::error::Error>> {
    let fixture = pob_fixtures::DesktopFixture::new("unique_categories")?;
    fs::write(
        fixture.root().join("soulcore.txt"),
        "New Category\nRuby Ring",
    )?;
    fs::write(
        fixture.root().join("amulet.txt"),
        "First Category\nRuby Ring",
    )?;
    let bases = [sample_base("Ruby Ring", "Ring")?];
    let index = BaseIndex::new(&bases, &BTreeMap::new());
    let generated = UniqueSource::new("generated_poe2.rs", "Generated Item\nRuby Ring".to_owned());
    let uniques = collect_uniques(Game::Poe2, fixture.root(), vec![generated], &index)?;
    let names: Vec<_> = uniques.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(names, ["First Category", "Generated Item", "New Category"]);
    Ok(())
}

#[test]
fn reports_source_and_item_for_unknown_or_missing_bases() -> Result<(), Box<dyn std::error::Error>>
{
    let fixture = pob_fixtures::DesktopFixture::new("unknown_base")?;
    let path = fixture.root().join("ring.txt");
    let index = BaseIndex::new(&[], &BTreeMap::new());
    fs::write(&path, "The Lost Ring\nMissing Ring")?;
    let unique_err = collect_uniques(Game::Poe1, fixture.root(), Vec::new(), &index)
        .err()
        .ok_or("accepted unknown unique base")?;
    assert!(
        unique_err.contains("ring.txt: unique 'The Lost Ring'"),
        "{unique_err}"
    );
    assert!(unique_err.contains("Missing Ring"), "{unique_err}");

    fs::write(&path, "The Lost Ring")?;
    let unique_err = collect_uniques(Game::Poe1, fixture.root(), Vec::new(), &index)
        .err()
        .ok_or("accepted missing unique base")?;
    assert!(
        unique_err.ends_with("ring.txt: unique 'The Lost Ring' has no base item line"),
        "{unique_err}"
    );

    let rares = fixture.root().join("rares.txt");
    fs::write(&rares, "Rare Ring\nMissing Ring")?;
    let rare_err = build_rares(
        Game::Poe1,
        &rares,
        &index,
        &ModsFile::default(),
        &ModScalability::default(),
    )
    .err()
    .ok_or("accepted unknown rare base")?;
    assert!(
        rare_err.ends_with("rares.txt: template 'Rare Ring' has unknown base \"Missing Ring\""),
        "{rare_err}"
    );

    let viscera = fixture.root().join("viscera.json");
    fs::write(&viscera, r#"["Witch's Head\nMissing Head"]"#)?;
    let viscera_err = build_viscera(&viscera, &index)
        .err()
        .ok_or("accepted unknown viscera base")?;
    assert!(
        viscera_err.ends_with(
            "viscera.json (item 1): Viscera 'Witch's Head' has unknown base 'Missing Head'"
        ),
        "{viscera_err}"
    );
    Ok(())
}

#[test]
fn builds_foulborn_excluding_might_of_the_meek() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = temp_file(
        "foulborn.toml",
        r#"
[uniques."Abyssus"]
OrigA = "MutB"

[uniques."Might of the Meek"]
OrigA = "MutB"
"#,
    )?;
    let mut mods = ModsFile::default();
    let entry = |line: &str| ModEntry {
        kind: None,
        affix: String::new(),
        lines: vec![line.to_owned()],
        stat_order: vec![1.0],
        level: 1,
        mod_tags: Vec::new(),
        unscalable: false,
        node_type: None,
    };
    mods.pools.insert(
        "ModItemExclusive".to_owned(),
        BTreeMap::from([("OrigA".to_owned(), entry("Old line"))]),
    );
    mods.pools.insert(
        "ModFoulborn".to_owned(),
        BTreeMap::from([("MutB".to_owned(), entry("New line"))]),
    );

    let built = build_foulborn(&cfg, &mods)?;
    let _ = fs::remove_file(&cfg);
    assert_eq!(built.len(), 1);
    assert_eq!(built[0].unique, "Abyssus");
    assert_eq!(built[0].original, vec!["Old line"]);
    assert_eq!(built[0].mutated, vec!["New line"]);
    Ok(())
}

#[test]
fn formats_viscera_including_wrapped_multiline_modifier() -> Result<(), Box<dyn std::error::Error>>
{
    let bases_vec = vec![sample_base("Witch's Head", "Viscera")?];
    let bases = BaseIndex::new(&bases_vec, &BTreeMap::new());
    let path = temp_file(
        "viscera.json",
        r#"["Witch's Head\nWitch's Head\nImplicits: 2\nIncreases and Reductions to Mana Regeneration Rate also apply to Energy\nShield Recharge Rate at (10-15)% of their value\n"]"#,
    )?;
    let built = build_viscera(&path, &bases)?;
    let _ = fs::remove_file(&path);
    assert_eq!(built.len(), 1);
    assert_eq!(
        built[0].raw,
        "Rarity: NORMAL\nWitch's Head\nImplicits: 1\n{range:0.5}Increases and Reductions to Mana Regeneration Rate also apply to Energy\nShield Recharge Rate at (10-15)% of their value"
    );
    Ok(())
}

#[test]
fn crafts_poe1_armour_rare_with_sockets_and_level_req() -> Result<(), Box<dyn std::error::Error>> {
    let mut helm = sample_base("Giantslayer Helmet", "Helmet")?;
    helm.req_level = 84;
    helm.req_str = 150;
    helm.socket_limit = Some(4);
    helm.armor = Some(ArmorStats {
        armor_min: 600.0,
        armor_max: 600.0,
        evasion_min: 0.0,
        evasion_max: 0.0,
        energy_shield_min: 0.0,
        energy_shield_max: 0.0,
        ward_min: 0.0,
        ward_max: 0.0,
        block_chance: 0.0,
        movement_penalty: 0.0,
    });
    let bases_vec = vec![helm];
    let bases = BaseIndex::new(&bases_vec, &BTreeMap::new());

    let mut mods = ModsFile::default();
    mods.pools.insert(
        "ModExplicit".to_owned(),
        BTreeMap::from([(
            "FlatArmour".to_owned(),
            ModEntry {
                kind: Some("Prefix".to_owned()),
                affix: "Stout".to_owned(),
                lines: vec!["+(40-60) to Armour".to_owned()],
                stat_order: vec![10.0],
                level: 50,
                mod_tags: vec!["defences".to_owned(), "armour".to_owned()],
                unscalable: false,
                node_type: None,
            },
        )]),
    );

    let path = temp_file(
        "rares.txt",
        "Armour Helmet\nGiantslayer Helmet\nCrafted: true\nPrefix: FlatArmour\n",
    )?;
    let built = build_rares(Game::Poe1, &path, &bases, &mods, &ModScalability::default())?;
    let _ = fs::remove_file(&path);
    assert_eq!(built.len(), 1);
    assert!(
        built[0]
            .raw
            .contains("Armour: 780\nArmourBasePercentile: 1")
    );
    assert!(built[0].raw.contains("Sockets: R-R-R-R"));
    assert!(built[0].raw.contains("LevelReq: 84"));
    assert!(
        built[0]
            .raw
            .contains("{tags:defences,armour}{prefix}+50 to Armour")
    );
    Ok(())
}
