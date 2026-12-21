use std::fs;

use pob_core::Game;
use pob_game_files::testing::temp_dir;
use pob_game_files::{SchemaOverrides, SpecSchema};

use super::{convert_spec_lua_to_json, vendored_schema};

const POE2_OVERRIDES_JSON: &str = include_str!("../../../../schemas/poe2-overrides.json");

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
        &["Mod", "IsDisabled", "ItemCategories"],
    ),
    ("CraftingItemClassCategories", &["ItemClasses"]),
    ("CurrencyExchange", &["BaseItemType"]),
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
    ("Essences", &["BaseItemType", "Tier", "AmuletMod"]),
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
    ("ItemClasses", &["Id", "Name"]),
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
    ("Mods", &["Id", "Name", "Level", "Domain"]),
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

const POE2_TABLES: &[(&str, &[&str])] = &[
    ("ActiveSkills", &["Id", "DisplayName", "Icon"]),
    ("ArmourTypes", &["BaseItemType"]),
    (
        "AtlasClassPassiveClasses",
        &[
            "Id",
            "Description",
            "MaxPoints",
            "TabActive",
            "TabInactive",
            "MasterNormal",
            "ActiveHover",
            "FrameBackground",
            "ButtonBase",
            "ButtonActive",
            "Tab",
        ],
    ),
    (
        "AtlasClassPassives",
        &[
            "Id",
            "Class",
            "KeystoneArt",
            "KeystoneArtActive",
            "Stats",
            "StatValues",
            "Name",
            "FlavourText",
            "Row",
        ],
    ),
    (
        "AtlasPassiveSkillSubTrees",
        &["Id", "PointSource", "BackgroundScale", "MapButton"],
    ),
    ("AttributeRequirements", &["BaseType"]),
    ("BaseItemTypes", &["Id", "Name", "ItemVisualIdentityKey"]),
    ("BuffDefinitions", &["Id"]),
    (
        "CharacterMeleeSkills",
        &["MainHandItem", "OffHandItem", "SkillGem"],
    ),
    ("CharacterSkillDisplayMods", &["Mod"]),
    ("ComponentCharges", &["BaseItemType"]),
    ("CostTypes", &["Resource", "ResourceString", "Divisor"]),
    (
        "DefaultMonsterStats",
        &[
            "Evasion",
            "Accuracy",
            "MonsterLife",
            "MinionLife",
            "Damage",
            "MinionDamage",
            "Armour",
            "AilmentThreshold",
            "PoiseThreshold",
            "LeechResistance",
        ],
    ),
    ("EndGameMaps", &["Id", "NativePacks"]),
    (
        "EssenceMods",
        &["Essence", "TargetItemCategory", "Mod1", "Mod2"],
    ),
    ("EssenceTargetItemCategories", &["ItemClasses"]),
    ("Essences", &["BaseItemType"]),
    ("Flasks", &["BaseItemType"]),
    ("FlavourText", &["Id", "Text"]),
    ("GameConstants", &["Id", "Value", "Divisor"]),
    ("GemEffects", &["Id", "GrantedEffect"]),
    ("GoldRespecPrices", &["Cost"]),
    ("GrantedEffects", &["Id"]),
    ("ItemClasses", &["Id", "Name"]),
    ("ItemExperiencePerLevel", &["ItemExperienceType"]),
    ("ItemInherentSkills", &["BaseItemType"]),
    ("ItemSpirit", &["BaseItemType"]),
    ("ItemVisualIdentity", &["Id", "DDSFile"]),
    (
        "LiquidEmotionOutcomes",
        &[
            "BaseItemType",
            "RadiusJewel",
            "RubyPrefix",
            "RubySuffix",
            "SapphirePrefix",
            "SapphireSuffix",
            "EmeraldPrefix",
            "EmeraldSuffix",
            "DiamondPrefix",
            "DiamondSuffix",
        ],
    ),
    ("MinionGemLevelScaling", &["MinionLevel"]),
    ("ModFamily", &["Id"]),
    ("ModType", &["Id"]),
    ("Mods", &["Id", "Name", "Level", "Domain"]),
    ("MonsterCategories", &["Type", "HudImage"]),
    (
        "MonsterPackEntries",
        &["MonsterPacksKey", "MonsterVarietiesKey"],
    ),
    (
        "MonsterPacks",
        &["Id", "WorldAreas", "AdditionalMonsters", "BossMonsters"],
    ),
    (
        "MonsterResistances",
        &[
            "NormalFire",
            "NormalCold",
            "NormalLightning",
            "NormalChaos",
            "RareFire",
            "RareCold",
            "RareLightning",
            "RareChaos",
        ],
    ),
    (
        "MonsterTypes",
        &[
            "Armour",
            "Evasion",
            "EnergyShield",
            "DamageSpread",
            "Resistances",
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
            "ExperienceMultiplier",
            "AttackCrit",
            "MonsterCategory",
        ],
    ),
    ("Origin", &["Id"]),
    (
        "PassiveSkills",
        &["Stats", "Stat1", "VariantType", "AreaLevel"],
    ),
    ("PassiveSkillVariants", &["Type", "Variant"]),
    ("PlayerMinionIntrinsicStats", &["Id", "Value"]),
    ("ShieldTypes", &["BaseItemType"]),
    ("SkillGems", &["BaseItemType", "GemEffects", "HoverImage"]),
    ("SoulCoreLimits", &["Id", "Limit"]),
    ("SoulCoreStatCategories", &["Id"]),
    (
        "SoulCoreStats",
        &[
            "Id",
            "Category",
            "Stats",
            "StatValue",
            "BondedStats",
            "BondedValues",
        ],
    ),
    ("SoulCoreTypes", &["Id"]),
    (
        "SoulCores",
        &[
            "BaseItemTypes",
            "Limit",
            "Type",
            "CanSocketInUniqueItems",
            "CanSocketInJewellery",
            "CanSocketInChakraSlots",
            "LevelReq",
        ],
    ),
    ("Stats", &["Id"]),
    ("Tags", &["Id"]),
    ("UniqueOrigins", &["Unique", "Origin"]),
    (
        "UniqueStashLayout",
        &["WordsKey", "ItemVisualIdentity", "IsAlternateArt"],
    ),
    ("UtilityFlaskBuffs", &["BuffDefinitionsKey"]),
    ("WeaponTypes", &["BaseItemType"]),
    ("WieldableClasses", &["ItemClass"]),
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
    assert_tables(Game::Poe1, &vendored_schema(Game::Poe1)?, POE1_TABLES)?;
    assert_tables(Game::Poe2, &vendored_schema(Game::Poe2)?, POE2_TABLES)?;
    Ok(())
}

#[test]
fn poe2_overrides_match_vendored_schema() -> Result<(), String> {
    let original = vendored_schema(Game::Poe2)?;
    let overrides = SchemaOverrides::from_json(POE2_OVERRIDES_JSON)
        .map_err(|err| format!("failed to parse poe2-overrides.json: {err}"))?;
    let mut updated = original.clone();
    updated
        .apply_overrides(&overrides)
        .map_err(|err| format!("failed to apply poe2-overrides.json: {err}"))?;
    assert_eq!(updated, original);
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
