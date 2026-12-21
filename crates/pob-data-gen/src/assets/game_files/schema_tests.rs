//! Checks that the vendored `.datc64` schemas cover every table and column the extractors read.

use pob_core::Game;
use pob_game_files::SpecSchema;

use super::schema::vendored_schema;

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
    (
        "Affinities",
        &[
            "Tier", "Key", "Name", "Type", "Stat1", "Stat7", "Value1", "Value7",
        ],
    ),
    ("AffinityStats", &["Stat", "Tier"]),
    ("AffinityTiers", &["Id"]),
    ("AffinityTypes", &["Tag"]),
    ("ArmourTypes", &["BaseItemType"]),
    ("AttributeRequirements", &["BaseType"]),
    ("BaseItemTypes", &["Id", "Name", "ItemVisualIdentityKey"]),
    ("BuffDefinitions", &["Id", "Stats"]),
    ("BuffTemplates", &["BuffDefinition", "StatValues"]),
    (
        "CharacterMeleeSkills",
        &["MainHandItem", "OffHandItem", "SkillGem"],
    ),
    ("CharacterSkillDisplayMods", &["Mod"]),
    (
        "CharmEmpowerments",
        &["BaseItemType", "Word", "BuffTemplate"],
    ),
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
        "Ascendancy",
        &[
            "Id",
            "Class",
            "Name",
            "PassiveTreeImage",
            "distanceTree",
            "isDisabled",
            "Replace",
            "UIArt",
        ],
    ),
    (
        "AscendancyPassiveSkillOverrides",
        &["OriginalNode", "SwitchedNode"],
    ),
    ("AlternatePassiveSkills", &["DDSIcon"]),
    ("BlightCraftingItems", &["NameShort", "Oil"]),
    (
        "BlightCraftingRecipes",
        &["BlightCraftingResultsKey", "Recipe"],
    ),
    ("BlightCraftingResults", &["PassiveSkillsKey"]),
    (
        "Characters",
        &[
            "Name",
            "IntegerId",
            "BaseStrength",
            "BaseDexterity",
            "BaseIntelligence",
            "PassiveTreeImage",
        ],
    ),
    (
        "ClassPassiveSkillOverrides",
        &["Character", "OriginalNode", "SwitchedNode"],
    ),
    ("PassiveJewelArt", &["Item", "JewelArt"]),
    ("PassiveJewelUniqueArt", &["WordsKey", "JewelArt"]),
    ("PassiveKeystoneList", &["Id"]),
    ("PassiveSkillMasteryGroups", &["MasteryArt"]),
    ("PassiveSkillQuestStaticRewards", &["PassiveSkill", "Icon"]),
    (
        "PassiveSkills",
        &[
            "Id",
            "Icon",
            "Stats",
            "Stat1",
            "PassiveSkillNodeId",
            "Name",
            "ClassStart",
            "Keystone",
            "Notable",
            "FlavourText",
            "IsOnlyImage",
            "JewelSocket",
            "Ascendancy",
            "AscendancyStart",
            "PassivePointsGranted",
            "MultipleChoice",
            "MultipleChoiceOption",
            "MasteryGroup",
            "Attribute",
            "GrantedSkill",
            "WeaponPointsGranted",
            "FreeAllocate",
            "ApplyToArmour?",
            "ConstraintNode",
            "AscendancyUnlock",
            "FrameArt",
            "VariantType",
            "DuelistMultiChoice",
            "DuelistMultiChoice2",
            "onlyWeaponSet",
        ],
    ),
    ("PassiveSkillTreeMasteryArt", &["Effect"]),
    (
        "PassiveSkillTreeNodeFrameArt",
        &["Id", "Normal", "CanAllocate", "Active"],
    ),
    ("PassiveSkillTrees", &["Id", "PassiveSkillGraph", "UIArt"]),
    (
        "PassiveSkillTreeUIArt",
        &[
            "GroupBackgroundSmall",
            "GroupBackgroundMedium",
            "GroupBackgroundLarge",
            "PassiveFrame",
            "KeystoneFrame",
            "NotableFrame",
            "JewelFrame",
        ],
    ),
    ("PassiveSkillVariants", &["Type", "Variant"]),
    ("PlayerMinionIntrinsicStats", &["Id", "Value"]),
    ("ShieldTypes", &["BaseItemType"]),
    ("SkillGems", &["BaseItemType", "GemEffects", "HoverImage"]),
    ("SkillGemsForUniqueStat", &["Id", "SkillGem"]),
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
    ("UniqueMagesLegacy", &["Name"]),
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
    let poe1 = vendored_schema(Game::Poe1)?;
    let poe2 = vendored_schema(Game::Poe2)?;
    assert_tables(Game::Poe1, &poe1, POE1_TABLES)?;
    assert_tables(Game::Poe1, &poe1, SHARED_KEYWORD_TABLES)?;
    assert_tables(Game::Poe2, &poe2, POE2_TABLES)?;
    assert_tables(Game::Poe2, &poe2, SHARED_KEYWORD_TABLES)?;
    Ok(())
}
