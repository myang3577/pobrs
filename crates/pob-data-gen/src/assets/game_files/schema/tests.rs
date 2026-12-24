use std::fs;

use pob_core::Game;
use pob_game_files::testing::temp_dir;
use pob_game_files::{SchemaOverrides, SpecSchema};

use super::poe2_tables::POE2_TABLES;
use super::{convert_spec_lua_to_json, vendored_schema};

const POE1_OVERRIDES_JSON: &str = include_str!("../../../../schemas/poe1-overrides.json");
const POE2_OVERRIDES_JSON: &str = include_str!("../../../../schemas/poe2-overrides.json");

const SHARED_KEYWORD_TABLES: &[(&str, &[&str])] = &[
    ("ActiveSkills", &["Description"]),
    ("GemEffects", &["Description"]),
    ("GemTags", &["Name"]),
    (
        "KeywordPopups",
        &["Id", "Name", "Description", "ItemReference", "ModReference"],
    ),
];

const POE1_TABLES: &[(&str, &[&str])] = &[
    (
        "ActiveSkills",
        &["Id", "DisplayName", "SkillTypes", "StatContextFlags"],
    ),
    ("ActiveSkillType", &["Id"]),
    ("AlternatePassiveAdditions", &["Id", "Stat1", "Stat2"]),
    (
        "AlternatePassiveSkills",
        &["Id", "Random", "Stat1", "Stat2", "Stat3", "Stat4"],
    ),
    ("ArmourTypes", &["BaseItemType"]),
    ("AtlasExiles", &["CitadelName"]),
    ("BaseItemTypes", &["Id", "Name", "ItemVisualIdentityKey"]),
    ("BuffDefinitions", &["Id"]),
    ("BuffTemplates", &["Stats"]),
    ("ClientStrings", &["Id", "Text"]),
    ("ComponentAttributeRequirements", &["BaseItemType"]),
    ("ComponentCharges", &["BaseItemType"]),
    ("CostTypes", &["Resource", "ResourceString", "Divisor"]),
    (
        "CraftingBenchOptions",
        &[
            "Mod",
            "IsDisabled",
            "IsAreaOption",
            "ItemClasses",
            "ItemCategories",
            "Cost_BaseItemTypes",
            "CostValue",
        ],
    ),
    ("CraftingItemClassCategories", &["ItemClasses"]),
    ("CurrencyExchange", &["BaseItemType", "EnabledInLeague"]),
    ("CurrencyItems", &["BaseItemType", "Action", "Description"]),
    (
        "DefaultMonsterStats",
        &[
            "Evasion",
            "Accuracy",
            "MonsterLife",
            "AltLife1",
            "AltLife2",
            "MinionLife",
            "Damage",
            "MinionDamage",
            "AilmentThreshold",
            "MonsterPhysConversionMulti",
        ],
    ),
    ("ElderGuardians", &["Name"]),
    (
        "DelveCraftingModifiers",
        &[
            "BaseItemType",
            "AddedMods",
            "ForcedAddMods",
            "Weight_Tags",
            "Weight_Values",
            "CorruptsItem",
            "RandomWeights",
            "NoTaglessMods",
            "FracturesItem",
        ],
    ),
    ("DelveCraftingModifierDescriptions", &["Description"]),
    ("DelveCraftingTags", &["TagsKey"]),
    (
        "Essences",
        &["BaseItemType", "Tier", "ItemLevelRestriction", "AmuletMod"],
    ),
    ("FishingHookTypes", &["Name"]),
    ("FishingLureTypes", &["Name"]),
    ("Flasks", &["BaseItemType"]),
    ("FlavourText", &["Id", "Text"]),
    ("GameConstants", &["Id", "Value", "Divisor"]),
    ("GemEffects", &["Id", "GrantedEffect"]),
    ("GrantedEffects", &["Id", "CastTime", "ActiveSkill"]),
    ("GrantedEffectsPerLevel", &["GrantedEffect", "Level"]),
    (
        "GrantedEffectStatSets",
        &[
            "Id",
            "ImplicitStats",
            "ConstantStats",
            "ConstantStatsValues",
        ],
    ),
    (
        "GrantedEffectStatSetsPerLevel",
        &[
            "GrantedEffect",
            "PlayerLevelReq",
            "AttackCritChance",
            "FloatStats",
            "BaseResolvedValues",
            "AdditionalStats",
            "AdditionalStatsValues",
            "AdditionalBooleanStats",
        ],
    ),
    ("IndexableNonActiveSupportGems", &["SupportGem"]),
    ("HarvestCraftFilters", &["BaseItem"]),
    (
        "HarvestCraftOptions",
        &[
            "Id",
            "Command",
            "Parameters",
            "LifeforceTypes",
            "LifeforceCosts",
        ],
    ),
    ("ItemClassCategories", &["Id"]),
    ("ItemClasses", &["Id", "Name", "ItemClassCategory"]),
    ("ItemisedCorpse", &["Monster"]),
    ("ItemVisualIdentity", &["Id", "DDSFile"]),
    (
        "Maps",
        &[
            "MonsterPacksKey",
            "Regular_WorldAreasKey",
            "Unique_WorldAreasKey",
        ],
    ),
    ("MinionDoublingStatTypes", &["Name"]),
    ("ModFamily", &["Id"]),
    ("ModType", &["Id"]),
    (
        "Mods",
        &["Id", "Name", "Level", "Domain", "Type", "Family", "Tags"],
    ),
    ("MonsterCategories", &["Name"]),
    (
        "MonsterMapDifficulty",
        &["AreaLevel", "DamagePercentIncrease"],
    ),
    (
        "MonsterPackEntries",
        &["MonsterPacksKey", "MonsterVarietiesKey"],
    ),
    (
        "MonsterPacks",
        &["Id", "WorldAreas", "BossMonster_MonsterVarietiesKeys"],
    ),
    (
        "MonsterResistances",
        &[
            "FireMerciless",
            "ColdMerciless",
            "LightningMerciless",
            "ChaosMerciless",
        ],
    ),
    (
        "MonsterTypes",
        &[
            "Id",
            "Armour",
            "Evasion",
            "EnergyShield",
            "DamageSpread",
            "Resistances",
            "AltLife1",
            "AltLife2",
            "BaseDamageIgnoresAttackSpeed",
        ],
    ),
    (
        "MonsterVarieties",
        &[
            "Id",
            "Name",
            "Type",
            "MovementSpeed",
            "MaximumAttackRange",
            "ObjectType",
            "Mods",
            "SpecialMods",
            "Tags",
            "GrantedEffects",
            "DamageMultiplier",
            "LifeMultiplier",
            "AttackDuration",
            "MainHandItemClass",
            "MonsterCategory",
        ],
    ),
    ("PassiveJewelRadii", &["Name"]),
    (
        "Rarity",
        &["Id", "MinMods", "MaxMods", "MaxPrefix", "MaxSuffix"],
    ),
    ("ShaperApparitionAbility", &["Name"]),
    ("ShieldTypes", &["BaseItemType"]),
    ("SkillGems", &["BaseItemType", "GemVariants"]),
    ("SpectreOverrides", &["Monster", "Spectre"]),
    ("Stats", &["Id"]),
    ("Tags", &["Id"]),
    ("Tinctures", &["BaseItemType"]),
    (
        "UniqueStashLayout",
        &["WordsKey", "ItemVisualIdentity", "IsAlternateArt"],
    ),
    ("VillageBalancePerLevelShared", &["GoldRespec"]),
    ("VirtualStatContextFlags", &["Id"]),
    ("WeaponTypes", &["BaseItemType"]),
    ("Words", &["Text", "Text2"]),
    ("WorldAreas", &["Id", "Name", "Act", "Tags"]),
];

fn assert_tables(
    game: Game,
    schema: &SpecSchema,
    required: &[(&str, &[&str])],
) -> Result<(), String> {
    if schema.table_count() == 0 {
        return Err(format!("{game} vendored schema is empty"));
    }
    for &(table, columns) in required {
        let cols = schema
            .columns(table)
            .map_err(|err| format!("{game} vendored schema lacks table {table}: {err}"))?;
        for &col in columns {
            if !cols.iter().any(|c| c.name == col) {
                return Err(format!(
                    "{game} vendored schema table {table} lacks column {col}"
                ));
            }
        }
    }
    Ok(())
}

#[test]
fn vendored_schemas_cover_all_extractor_tables() -> Result<(), String> {
    let poe1 = vendored_schema(Game::Poe1)?;
    let poe2 = vendored_schema(Game::Poe2)?;
    assert_tables(Game::Poe1, &poe1, POE1_TABLES)?;
    assert_tables(Game::Poe1, &poe1, SHARED_KEYWORD_TABLES)?;
    assert_tables(Game::Poe2, &poe2, POE2_TABLES)?;
    assert_tables(Game::Poe2, &poe2, SHARED_KEYWORD_TABLES)?;
    Ok(())
}

#[test]
fn overrides_match_vendored_schemas() -> Result<(), String> {
    for (game, json) in [
        (Game::Poe1, POE1_OVERRIDES_JSON),
        (Game::Poe2, POE2_OVERRIDES_JSON),
    ] {
        let original = vendored_schema(game)?;
        let overrides = SchemaOverrides::from_json(json)
            .map_err(|err| format!("failed to parse the {game} overrides: {err}"))?;
        let mut updated = original.clone();
        updated
            .apply_overrides(&overrides)
            .map_err(|err| format!("failed to apply the {game} overrides: {err}"))?;
        assert_eq!(updated, original);
    }
    Ok(())
}

#[test]
fn convert_schema_preserves_poe2_atlas_overrides() -> Result<(), String> {
    let dir = temp_dir("schema-overrides").map_err(|err| err.to_string())?;
    let spec_path = dir.join("spec.lua");
    let overrides_path = dir.join("overrides.json");
    let out_path = dir.join("out.json");

    let spec = "\
return {
\tAtlasPassiveSkillSubTrees={
\t\t[1]={
\t\t\tlist=false,
\t\t\tname=\"Id\",
\t\t\trefTo=\"\",
\t\t\ttype=\"String\"
\t\t},
\t\t[2]={
\t\t\tlist=false,
\t\t\tname=\"\",
\t\t\trefTo=\"ClientStrings\",
\t\t\ttype=\"Key\"
\t\t},
\t\t[3]={
\t\t\tlist=false,
\t\t\tname=\"\",
\t\t\trefTo=\"\",
\t\t\ttype=\"Float\"
\t\t}
\t}
}
";
    let overrides = r#"{
        "atlaspassiveskillsubtrees": [
            { "index": 1, "name": "PointSource", "type": "Key", "ref_to": "ClientStrings" },
            { "index": 2, "name": "BackgroundScale", "type": "Float" },
            { "index": 3, "name": "MapButton", "type": "String", "append": true }
        ]
    }"#;
    fs::write(&spec_path, spec).map_err(|err| err.to_string())?;
    fs::write(&overrides_path, overrides).map_err(|err| err.to_string())?;

    let (tables, columns) = convert_spec_lua_to_json(&spec_path, &out_path, Some(&overrides_path))?;
    assert_eq!((tables, columns), (1, 4));

    let json = fs::read_to_string(&out_path).map_err(|err| err.to_string())?;
    let schema = SpecSchema::from_json(&json).map_err(|err| err.to_string())?;
    assert_tables(
        Game::Poe2,
        &schema,
        &[(
            "AtlasPassiveSkillSubTrees",
            &["Id", "PointSource", "BackgroundScale", "MapButton"],
        )],
    )?;
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}
