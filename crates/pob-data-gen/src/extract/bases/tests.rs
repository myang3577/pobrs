//! Synthetic-install tests for `PoE` 1 base extraction, unfinished-update reporting, and data
//! parity ledger enforcement.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use pob_game_files::testing::{Layout, datc64, spec_lua, write_install};
use pob_game_files::{ColumnType, DatColumn, Value};

use super::{BasesConfig, extract_bases};
use crate::extract::data_parity::check_bases_parity;
use crate::game_data::BaseItemDef;

const POE1_BUILD: u32 = 333_804;

fn col(name: &str, ty: ColumnType) -> DatColumn {
    DatColumn {
        name: name.to_owned(),
        ty,
        list: false,
    }
}

fn list_col(name: &str, ty: ColumnType) -> DatColumn {
    DatColumn {
        name: name.to_owned(),
        ty,
        list: true,
    }
}

fn text(value: &str) -> Value {
    Value::String(value.to_owned())
}

fn utf16_le_with_bom(content: &str) -> Vec<u8> {
    let mut out = vec![0xFF, 0xFE];
    out.extend(content.encode_utf16().flat_map(u16::to_le_bytes));
    out
}

fn fresh_temp_dir(label: &str) -> Result<PathBuf, String> {
    let dir =
        std::env::temp_dir().join(format!("pob-data-gen-bases-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
    Ok(dir)
}

fn write_plist(install_dir: &Path, app_name: &str, build: u32) -> Result<(), String> {
    let plist = install_dir.join(format!("{app_name}.app/Contents/Info.plist"));
    if let Some(parent) = plist.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    fs::write(
        &plist,
        format!("<dict><key>CFBundleVersion</key><string>{build}</string></dict>"),
    )
    .map_err(|err| err.to_string())
}

fn poe1_core_schema() -> Vec<(&'static str, Vec<DatColumn>)> {
    vec![
        (
            "BaseItemTypes",
            vec![
                col("Id", ColumnType::String),
                col("Name", ColumnType::String),
                col("BaseType", ColumnType::String),
                col("DropLevel", ColumnType::Int),
                list_col("ImplicitMods", ColumnType::Key),
                list_col("Tags", ColumnType::Key),
            ],
        ),
        ("Tags", vec![col("Id", ColumnType::String)]),
        ("Stats", vec![col("Id", ColumnType::String)]),
        (
            "Mods",
            vec![
                col("Id", ColumnType::String),
                col("Level", ColumnType::Int),
                col("Stat1", ColumnType::Key),
                col("Stat2", ColumnType::Key),
                col("Stat3", ColumnType::Key),
                col("Stat4", ColumnType::Key),
                col("Stat5", ColumnType::Key),
                col("Stat6", ColumnType::Key),
                col("Stat1Value", ColumnType::Interval),
                col("Stat2Value", ColumnType::Interval),
                col("Stat3Value", ColumnType::Interval),
                col("Stat4Value", ColumnType::Interval),
                col("Stat5Value", ColumnType::Interval),
                col("Stat6Value", ColumnType::Interval),
                list_col("ImplicitTags", ColumnType::Key),
            ],
        ),
    ]
}

fn poe1_item_schema() -> Vec<(&'static str, Vec<DatColumn>)> {
    vec![
        (
            "WeaponTypes",
            vec![
                col("BaseItemType", ColumnType::Key),
                col("CritChance", ColumnType::Int),
                col("Speed", ColumnType::Int),
                col("DamageMin", ColumnType::Int),
                col("DamageMax", ColumnType::Int),
                col("Range", ColumnType::Int),
            ],
        ),
        (
            "ArmourTypes",
            vec![
                col("BaseItemType", ColumnType::Key),
                col("ArmourMin", ColumnType::Int),
                col("ArmourMax", ColumnType::Int),
                col("EvasionMin", ColumnType::Int),
                col("EvasionMax", ColumnType::Int),
                col("EnergyShieldMin", ColumnType::Int),
                col("EnergyShieldMax", ColumnType::Int),
                col("MovementPenalty", ColumnType::Int),
                col("WardMin", ColumnType::Int),
                col("WardMax", ColumnType::Int),
            ],
        ),
        (
            "ShieldTypes",
            vec![
                col("BaseItemType", ColumnType::Key),
                col("Block", ColumnType::Int),
            ],
        ),
        (
            "Flasks",
            vec![
                col("BaseItemType", ColumnType::Key),
                col("LifePerUse", ColumnType::Int),
                col("ManaPerUse", ColumnType::Int),
                col("RecoveryTime", ColumnType::Int),
                col("Buff", ColumnType::Key),
                list_col("BuffMagnitudes", ColumnType::Int),
            ],
        ),
        (
            "BuffDefinitions",
            vec![
                col("Id", ColumnType::String),
                list_col("Stats", ColumnType::Key),
                list_col("GrantedFlags", ColumnType::Key),
            ],
        ),
        (
            "ComponentCharges",
            vec![
                col("BaseItemType", ColumnType::String),
                col("Max", ColumnType::Int),
                col("PerUse", ColumnType::Int),
            ],
        ),
        (
            "Tinctures",
            vec![
                col("BaseItemType", ColumnType::Key),
                col("ManaBurn", ColumnType::Int),
                col("CoolDown", ColumnType::Int),
            ],
        ),
        (
            "ComponentAttributeRequirements",
            vec![
                col("BaseItemType", ColumnType::String),
                col("Str", ColumnType::Int),
                col("Dex", ColumnType::Int),
                col("Int", ColumnType::Int),
            ],
        ),
    ]
}

fn poe1_schema() -> Vec<(&'static str, Vec<DatColumn>)> {
    let mut defs = poe1_core_schema();
    defs.extend(poe1_item_schema());
    defs
}

fn mod_row(id: &str, level: i32, stat1: usize, val1: (i32, i32), tag: usize) -> Vec<Value> {
    vec![
        text(id),
        Value::Int(level),
        Value::Key(Some(stat1)),
        Value::Key(None),
        Value::Key(None),
        Value::Key(None),
        Value::Key(None),
        Value::Key(None),
        Value::Interval(val1.0, val1.1),
        Value::Interval(0, 0),
        Value::Interval(0, 0),
        Value::Interval(0, 0),
        Value::Interval(0, 0),
        Value::Interval(0, 0),
        Value::List(vec![Value::Key(Some(tag))]),
    ]
}

fn poe1_text_files() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (
            "Metadata/Items/AbstractBase.it",
            utf16_le_with_bom("extends \"nothing\"\n\ttag = \"default\"\n\ttag = \"drop_me\"\n"),
        ),
        (
            "Metadata/Items/Rings/AbstractRing.it",
            utf16_le_with_bom(
                "extends \"Metadata/Items/AbstractBase\"\n\tremove_tag = \"drop_me\"\n\ttag = \"ring\"\n",
            ),
        ),
        (
            "Metadata/StatDescriptions/stat_descriptions.csd",
            utf16_le_with_bom(
                "description\n\t1 base_maximum_life\n\t1\n\t\t1|# \"{0:+d} to maximum Life\"\n\
                 description\n\t1 local_flask_movement_speed_+%\n\t1\n\t\t1|# \"{0}% increased Movement Speed\"\n",
            ),
        ),
        (
            "Metadata/StatDescriptions/tincture_stat_descriptions.csd",
            utf16_le_with_bom("include \"Metadata/StatDescriptions/stat_descriptions.csd\"\n"),
        ),
    ]
}

fn poe1_base_rows() -> Vec<Vec<Value>> {
    vec![
        vec![
            text("Metadata/Items/Rings/Ring1"),
            text("Coral Ring"),
            text("Metadata/Items/Rings/AbstractRing"),
            Value::Int(1),
            Value::List(vec![Value::Key(Some(0))]),
            Value::List(vec![Value::Key(Some(1))]),
        ],
        vec![
            text("Metadata/Items/Rings/Ring2Royale"),
            text("Royale Ring"),
            text("nothing"),
            Value::Int(1),
            Value::List(vec![]),
            Value::List(vec![]),
        ],
        vec![
            text("Metadata/Items/Armours/BodyArmours/BodyStr1"),
            text("Plate Vest"),
            text("nothing"),
            Value::Int(6),
            Value::List(vec![]),
            Value::List(vec![]),
        ],
        vec![
            text("Metadata/Items/Flasks/FlaskUtility6"),
            text("Quicksilver Flask"),
            text("nothing"),
            Value::Int(4),
            Value::List(vec![]),
            Value::List(vec![]),
        ],
        vec![
            text("Metadata/Items/Tinctures/Tincture1"),
            text("Prismatic Tincture"),
            text("nothing"),
            Value::Int(12),
            Value::List(vec![]),
            Value::List(vec![Value::Key(Some(2))]),
        ],
    ]
}

fn schema_cols<'a>(schema_defs: &'a [(&str, Vec<DatColumn>)], name: &str) -> &'a [DatColumn] {
    schema_defs
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(&[], |(_, c)| c.as_slice())
}

fn poe1_core_tables(
    schema_defs: &[(&str, Vec<DatColumn>)],
) -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    let cols = |name| schema_cols(schema_defs, name);
    Ok(vec![
        (
            "Data/Tags.datc64",
            datc64(
                cols("Tags"),
                &[
                    vec![text("life")],
                    vec![text("custom_ring")],
                    vec![text("tincture")],
                ],
            )?,
        ),
        (
            "Data/Stats.datc64",
            datc64(
                cols("Stats"),
                &[
                    vec![text("base_maximum_life")],
                    vec![text("local_flask_movement_speed_+%")],
                ],
            )?,
        ),
        (
            "Data/Mods.datc64",
            datc64(
                cols("Mods"),
                &[mod_row("RingLifeImplicit", 10, 0, (20, 30), 0)],
            )?,
        ),
        (
            "Data/BaseItemTypes.datc64",
            datc64(cols("BaseItemTypes"), &poe1_base_rows())?,
        ),
        ("Data/WeaponTypes.datc64", datc64(cols("WeaponTypes"), &[])?),
        ("Data/ShieldTypes.datc64", datc64(cols("ShieldTypes"), &[])?),
    ])
}

fn poe1_item_tables(
    schema_defs: &[(&str, Vec<DatColumn>)],
) -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    let cols = |name| schema_cols(schema_defs, name);
    Ok(vec![
        (
            "Data/ArmourTypes.datc64",
            datc64(
                cols("ArmourTypes"),
                &[vec![
                    Value::Key(Some(2)),
                    Value::Int(19),
                    Value::Int(27),
                    Value::Int(0),
                    Value::Int(0),
                    Value::Int(0),
                    Value::Int(0),
                    Value::Int(5),
                    Value::Int(0),
                    Value::Int(0),
                ]],
            )?,
        ),
        (
            "Data/BuffDefinitions.datc64",
            datc64(
                cols("BuffDefinitions"),
                &[vec![
                    text("flask_utility_sprint"),
                    Value::List(vec![Value::Key(Some(1))]),
                    Value::List(vec![]),
                ]],
            )?,
        ),
        (
            "Data/Flasks.datc64",
            datc64(
                cols("Flasks"),
                &[vec![
                    Value::Key(Some(3)),
                    Value::Int(0),
                    Value::Int(0),
                    Value::Int(60),
                    Value::Key(Some(0)),
                    Value::List(vec![Value::Int(40)]),
                ]],
            )?,
        ),
        (
            "Data/ComponentCharges.datc64",
            datc64(
                cols("ComponentCharges"),
                &[vec![
                    text("Metadata/Items/Flasks/FlaskUtility6"),
                    Value::Int(60),
                    Value::Int(30),
                ]],
            )?,
        ),
        (
            "Data/Tinctures.datc64",
            datc64(
                cols("Tinctures"),
                &[vec![Value::Key(Some(4)), Value::Int(700), Value::Int(8000)]],
            )?,
        ),
        (
            "Data/ComponentAttributeRequirements.datc64",
            datc64(
                cols("ComponentAttributeRequirements"),
                &[vec![
                    text("Metadata/Items/Armours/BodyArmours/BodyStr1"),
                    Value::Int(12),
                    Value::Int(0),
                    Value::Int(0),
                ]],
            )?,
        ),
    ])
}

fn poe1_table_files(
    schema_defs: &[(&str, Vec<DatColumn>)],
) -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    let mut files = poe1_core_tables(schema_defs)?;
    files.extend(poe1_item_tables(schema_defs)?);
    Ok(files)
}

#[test]
fn extracts_poe1_bases_with_tags_implicits_stats_flasks_and_tinctures() -> Result<(), String> {
    let root = fresh_temp_dir("poe1")?;
    let schema_defs = poe1_schema();
    let spec_refs: Vec<(&str, &[DatColumn])> = schema_defs
        .iter()
        .map(|(name, cols)| (*name, cols.as_slice()))
        .collect();
    let spec_path = root.join("spec.lua");
    fs::write(&spec_path, spec_lua(&spec_refs)).map_err(|err| err.to_string())?;

    let mut files_owned = poe1_text_files();
    files_owned.extend(poe1_table_files(&schema_defs)?);
    let files_refs: Vec<(&str, &[u8])> = files_owned
        .iter()
        .map(|(path, bytes)| (*path, bytes.as_slice()))
        .collect();
    let install_dir = root.join("install");
    fs::create_dir_all(&install_dir).map_err(|err| err.to_string())?;
    write_install(&install_dir, Layout::GgpkV3, &files_refs).map_err(|err| err.to_string())?;
    write_plist(&install_dir, "Path of Exile", POE1_BUILD)?;

    let extracted = extract_bases(&BasesConfig {
        game: Game::Poe1,
        install: install_dir.join("Content.ggpk"),
        spec: spec_path,
        client_build: POE1_BUILD,
    })?;
    verify_poe1_extracted(&extracted.bases)?;

    let report = check_bases_parity(
        Game::Poe1,
        &extracted.bases,
        &extracted.bases,
        &root.join("ledger"),
        None,
    )?;
    assert!(report.is_clean());
    let _ = fs::remove_dir_all(&root);
    Ok(())
}

fn verify_poe1_extracted(bases: &[BaseItemDef]) -> Result<(), String> {
    assert_eq!(bases.len(), 4);
    let by_name: BTreeMap<&str, &BaseItemDef> =
        bases.iter().map(|b| (b.name.as_str(), b)).collect();
    assert!(!by_name.contains_key("Royale Ring"));

    let ring = by_name["Coral Ring"];
    assert_eq!(ring.item_type, "Ring");
    assert_eq!(ring.tags, ["custom_ring", "default", "ring"]);
    assert_eq!(
        ring.influence_tags.get("shaper").map(String::as_str),
        Some("ring_shaper")
    );
    assert_eq!(ring.implicit.as_deref(), Some("+(20-30) to maximum Life"));
    assert_eq!(ring.implicit_mod_types, vec![vec!["life"]]);
    assert_eq!(ring.req_level, 8);

    let vest = by_name["Plate Vest"];
    assert_eq!(vest.sub_type.as_deref(), Some("Armour"));
    assert_eq!(vest.socket_limit, Some(6));
    assert_eq!((vest.req_level, vest.req_str), (6, 12));
    let armor = vest.armor.as_ref().ok_or("missing armor")?;
    assert_eq!(
        (armor.armor_min, armor.armor_max, armor.movement_penalty),
        (19.0, 27.0, -5.0)
    );

    let flask = by_name["Quicksilver Flask"]
        .flask
        .as_ref()
        .ok_or("missing flask")?;
    assert_eq!(
        (flask.duration, flask.charges_used, flask.charges_max),
        (6.0, 30.0, 60.0)
    );
    assert_eq!(flask.buff, ["40% increased Movement Speed"]);

    let tinc = by_name["Prismatic Tincture"]
        .tincture
        .as_ref()
        .ok_or("missing tincture")?;
    assert_eq!((tinc.mana_burn, tinc.cooldown), (0.7, 8.0));
    Ok(())
}

#[test]
fn reports_update_not_finished_for_poe1_unfinished_install() -> Result<(), String> {
    let root = fresh_temp_dir("poe1-unfinished")?;
    let install_dir = root.join("install");
    fs::create_dir_all(&install_dir).map_err(|err| err.to_string())?;
    write_install(&install_dir, Layout::Folder, &[("Data/Mods.datc64", b"m")])
        .map_err(|err| err.to_string())?;
    fs::write(install_dir.join("Bundles2/_.index.bin"), []).map_err(|err| err.to_string())?;
    write_plist(&install_dir, "Path of Exile", POE1_BUILD)?;
    let spec_path = root.join("spec.lua");
    fs::write(&spec_path, "return {}\n").map_err(|err| err.to_string())?;

    let err = extract_bases(&BasesConfig {
        game: Game::Poe1,
        install: install_dir,
        spec: spec_path,
        client_build: POE1_BUILD,
    })
    .err()
    .unwrap_or_default();
    assert!(
        err.contains("has not finished its update"),
        "expected UpdateNotFinished error, got: {err}"
    );
    let _ = fs::remove_dir_all(&root);
    Ok(())
}
