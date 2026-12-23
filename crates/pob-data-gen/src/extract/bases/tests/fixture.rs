//! Synthetic `PoE` 1 game install fixtures (`.datc64` tables, `.it` files, `.csd` descriptions).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use pob_game_files::testing::datc64;
use pob_game_files::{ColumnType, DatColumn, Value};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

pub(super) const POE1_BUILD: u32 = 333_804;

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

pub(super) fn fresh_temp_dir(label: &str) -> Result<PathBuf, String> {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "pob-data-gen-bases-{label}-{}-{id}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
    Ok(dir)
}

pub(super) fn write_plist(install_dir: &Path, app_name: &str, build: u32) -> Result<(), String> {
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
                col("FlavourTextKey", ColumnType::Key),
                list_col("ImplicitMods", ColumnType::Key),
                list_col("Tags", ColumnType::Key),
                list_col("EnchantMods", ColumnType::Key),
                col("ItemClass", ColumnType::Key),
            ],
        ),
        (
            "ItemClasses",
            vec![
                col("Id", ColumnType::String),
                col("Name", ColumnType::String),
                col("CanBeCorrupted", ColumnType::Bool),
                col("CanHaveInfluence", ColumnType::Bool),
            ],
        ),
        (
            "AlternateQualityTypes",
            vec![
                col("Id", ColumnType::String),
                col("Description", ColumnType::String),
                col("BaseItemType", ColumnType::Key),
            ],
        ),
        ("FlavourText", vec![col("Text", ColumnType::String)]),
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

pub(super) fn poe1_schema() -> Vec<(&'static str, Vec<DatColumn>)> {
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

pub(super) fn poe1_text_files() -> Vec<(&'static str, Vec<u8>)> {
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

/// A base row of the item class row `class` with no flavour text, implicits, tags, or enchants.
fn plain_base_row(id: &str, name: &str, drop_level: i32, class: usize) -> Vec<Value> {
    vec![
        text(id),
        text(name),
        text("nothing"),
        Value::Int(drop_level),
        Value::Key(None),
        Value::List(vec![]),
        Value::List(vec![]),
        Value::List(vec![]),
        Value::Key(Some(class)),
    ]
}

fn poe1_base_rows() -> Vec<Vec<Value>> {
    vec![
        vec![
            text("Metadata/Items/Rings/Ring1"),
            text("Coral Ring"),
            text("Metadata/Items/Rings/AbstractRing"),
            Value::Int(1),
            Value::Key(Some(0)),
            Value::List(vec![Value::Key(Some(0))]),
            Value::List(vec![Value::Key(Some(1))]),
            Value::List(vec![]),
            Value::Key(Some(0)),
        ],
        plain_base_row("Metadata/Items/Rings/Ring2Royale", "Royale Ring", 1, 0),
        plain_base_row(
            "Metadata/Items/Armours/BodyArmours/BodyStr1",
            "Plate Vest",
            6,
            1,
        ),
        plain_base_row(
            "Metadata/Items/Flasks/FlaskUtility6",
            "Quicksilver Flask",
            4,
            2,
        ),
        vec![
            text("Metadata/Items/Tinctures/Tincture1"),
            text("Prismatic Tincture"),
            text("nothing"),
            Value::Int(12),
            Value::Key(None),
            Value::List(vec![]),
            Value::List(vec![Value::Key(Some(2))]),
            Value::List(vec![]),
            Value::Key(Some(3)),
        ],
        plain_base_row(
            "Metadata/Items/Currency/CurrencyJewelleryQualityAttack",
            "Abrasive Catalyst",
            1,
            4,
        ),
    ]
}

/// Rings and Body Armours can be corrupted and influenced; Utility Flasks only corrupted.
fn poe1_item_class_rows() -> Vec<Vec<Value>> {
    [
        ("Ring", "Rings", true, true),
        ("Body Armour", "Body Armours", true, true),
        ("UtilityFlask", "Utility Flasks", true, false),
        ("Tincture", "Tinctures", false, false),
        ("StackableCurrency", "Stackable Currency", false, false),
    ]
    .into_iter()
    .map(|(id, name, corrupt, influence)| {
        vec![
            text(id),
            text(name),
            Value::Bool(corrupt),
            Value::Bool(influence),
        ]
    })
    .collect()
}

/// A catalyst and a quality kind of maps, which the export skips.
fn poe1_quality_type_rows() -> Vec<Vec<Value>> {
    vec![
        vec![
            text("JewelleryAttackQuality"),
            text("Quality (Attack Modifiers)"),
            Value::Key(Some(5)),
        ],
        vec![
            text("MapRarityQuality"),
            text("Quality (Rarity)"),
            Value::Key(Some(2)),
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
            "Data/FlavourText.datc64",
            datc64(
                cols("FlavourText"),
                &[vec![text("{Bound} in coral.\r\n<default>Tide note")]],
            )?,
        ),
        (
            "Data/BaseItemTypes.datc64",
            datc64(cols("BaseItemTypes"), &poe1_base_rows())?,
        ),
        (
            "Data/ItemClasses.datc64",
            datc64(cols("ItemClasses"), &poe1_item_class_rows())?,
        ),
        (
            "Data/AlternateQualityTypes.datc64",
            datc64(cols("AlternateQualityTypes"), &poe1_quality_type_rows())?,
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

pub(super) fn poe1_table_files(
    schema_defs: &[(&str, Vec<DatColumn>)],
) -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    let mut files = poe1_core_tables(schema_defs)?;
    files.extend(poe1_item_tables(schema_defs)?);
    Ok(files)
}
