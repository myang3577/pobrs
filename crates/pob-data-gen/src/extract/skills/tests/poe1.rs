//! The `PoE` 1 export of an active skill gem and a support gem.

use pob_core::Game;
use pob_game_files::ColumnType::{Bool, Float, Int, Key, ShortKey, String as Text};

use super::super::poe1::{GEM_LIST, Poe1Skills};
use super::tables::prelude::*;

fn skill_tables() -> Result<Tables, String> {
    let tables = add_stats(
        Tables::default(),
        &[
            ("spell_minimum_base_fire_damage", true),
            ("spell_maximum_base_fire_damage", true),
            ("base_skill_effect_duration", false),
            ("is_area_damage", false),
            ("fire_burst_quality", false),
            ("dummy_stat_display_nothing", false),
            ("active_skill_base_radius_+", false),
        ],
    )?;
    let tables = add_ids(
        tables,
        "ActiveSkillType",
        &["Spell", "Area", "Triggered", "Damage"],
    )?;
    let tables = add_ids(tables, "ItemClasses", &["Wand", "Bow"])?;
    let tables = add_ids(tables, "ItemExperienceTypes", &["Gem"])?;
    tables
        .add(
            "ActiveSkills",
            &[
                col("Id", Text),
                col("DisplayName", Text),
                col("Description", Text),
                list("SkillTypes", Key),
                list("WeaponRestrictions", Key),
                list("MinionSkillTypes", Key),
                col("SkillTotem", Int),
            ],
            &[vec![
                s("fire_burst"),
                s("Fire Burst"),
                s("Deals \"fire\"\r\ndamage."),
                keys(&[0, 1]),
                keys(&[]),
                keys(&[]),
                i(22),
            ]],
        )?
        .add(
            "GrantedEffectStatSets",
            &[
                col("Id", Text),
                list("ImplicitStats", Key),
                list("ConstantStats", Key),
                list("ConstantStatsValues", Int),
                col("BaseEffectiveness", Float),
                col("IncrementalEffectiveness", Float),
            ],
            &[
                vec![
                    s("FireBurst"),
                    keys(&[6]),
                    keys(&[2]),
                    ints(&[4000]),
                    f(1.5),
                    f(0.0),
                ],
                vec![
                    s("SupportBlast"),
                    keys(&[]),
                    keys(&[]),
                    ints(&[]),
                    f(1.0),
                    f(0.0),
                ],
            ],
        )
}

fn effect_tables(tables: Tables) -> Result<Tables, String> {
    tables.add(
        "GrantedEffects",
        &[
            col("Id", Text),
            col("IsSupport", Bool),
            list("SupportTypes", Key),
            list("AddTypes", Key),
            list("ExcludeTypes", Key),
            col("Attribute", Int),
            col("SupportGemsOnly", Bool),
            col("IgnoreMinionTypes", Bool),
            col("PlusVersionOf", ShortKey),
            list("WeaponRestrictions", Key),
            col("CastTime", Int),
            col("CannotBeSupported", Bool),
            col("ActiveSkill", Key),
            col("GrantedEffectStatSets", Key),
        ],
        &[
            vec![
                s("FireBurst"),
                b(false),
                keys(&[]),
                keys(&[]),
                keys(&[]),
                i(3),
                b(false),
                b(false),
                null(),
                keys(&[]),
                i(750),
                b(false),
                k(0),
                k(0),
            ],
            vec![
                s("SupportBlast"),
                b(true),
                keys(&[0]),
                keys(&[2]),
                keys(&[3]),
                i(1),
                b(true),
                b(false),
                null(),
                keys(&[0, 1]),
                i(0),
                b(false),
                null(),
                k(1),
            ],
        ],
    )
}

fn gem_tables(tables: Tables) -> Result<Tables, String> {
    let tags = [
        ("spell", "Spell"),
        ("area", "[AreaOfEffect|AoE]"),
        ("support", "Support"),
    ];
    add_gem_tags(tables, &tags)?
        .add(
            "GemEffects",
            &[
                col("Id", Text),
                col("Name", Text),
                col("GrantedEffect", Key),
                col("GrantedEffect2", Key),
                col("Description", Text),
                col("SecondarySupportName", Text),
                list("Tags", Key),
            ],
            &[
                vec![
                    s("FireBurst"),
                    s(""),
                    k(0),
                    null(),
                    s(""),
                    s(""),
                    keys(&[0, 1]),
                ],
                vec![
                    s("SupportBlast"),
                    s(""),
                    k(1),
                    null(),
                    s("Supports spells."),
                    s(""),
                    keys(&[2]),
                ],
            ],
        )?
        .add(
            "BaseItemTypes",
            &[
                col("Id", Text),
                col("Name", Text),
                col("FlavourTextKey", Key),
            ],
            &[
                vec![
                    s("Metadata/Items/Gems/SkillGemFireBurst"),
                    s("Fire Burst"),
                    k(0),
                ],
                vec![
                    s("Metadata/Items/Gems/SupportGemBlast"),
                    s("Blast Support"),
                    null(),
                ],
            ],
        )?
        .add(
            "FlavourText",
            &[col("Text", Text)],
            &[vec![s(" Burn.\r\n\r\n \"All\" ")]],
        )?
        .add(
            "ItemExperiencePerLevel",
            &[col("ItemExperienceType", Key)],
            &[vec![k(0)], vec![k(0)], vec![k(0)]],
        )?
        .add(
            "SkillGems",
            &skill_gem_columns("GemVariants"),
            &[
                vec![
                    k(0),
                    i(0),
                    i(0),
                    i(100),
                    b(false),
                    b(false),
                    k(0),
                    keys(&[0]),
                ],
                vec![k(1), i(50), i(0), i(0), b(false), b(true), k(0), keys(&[1])],
            ],
        )
}

/// The `GrantedEffectsPerLevel` columns that the test leaves at zero.
const ZERO_LEVEL_VALUES: [&str; 11] = [
    "ManaReservationFlat",
    "ManaReservationPercent",
    "LifeReservationFlat",
    "LifeReservationPercent",
    "AttackSpeedMultiplier",
    "AttackTime",
    "PvPDamageMultiplier",
    "StoredUses",
    "VaalSouls",
    "VaalStoredUses",
    "SoulGainPreventionDuration",
];

fn level_tables(tables: Tables) -> Result<Tables, String> {
    let level = |effect: usize, level: i32, requirement: f32, mana: &[i32], extra: [i32; 2]| {
        let [cost_multiplier, cooldown] = extra;
        let mut row = vec![
            k(effect),
            i(level),
            f(requirement),
            ints(mana),
            keys(&vec![0; mana.len()]),
            i(cost_multiplier),
            i(cooldown),
        ];
        row.extend(zeros(&ZERO_LEVEL_VALUES));
        row
    };
    let mut columns = vec![
        col("GrantedEffect", Key),
        col("Level", Int),
        col("PlayerLevelReq", Float),
        list("CostAmounts", Int),
        list("CostTypes", Key),
        col("CostMultiplier", Int),
        col("Cooldown", Int),
    ];
    columns.extend(int_columns(&ZERO_LEVEL_VALUES));
    let rows = [
        level(0, 1, 1.0, &[5], [100, 0]),
        level(0, 2, 2.0, &[6], [100, 500]),
        level(1, 1, 1.0, &[], [130, 0]),
    ];
    let tables = add_costs(tables)?
        .add("GrantedEffectsPerLevel", &columns, &rows)?
        .add(
            "GrantedEffectQualityStats",
            &[
                col("GrantedEffect", Key),
                list("GrantedStats", Key),
                list("StatValues", Int),
            ],
            &[vec![k(0), keys(&[4, 5]), ints(&[1500, 1000])]],
        )?;
    stat_level_tables(tables)
}

fn stat_level_tables(tables: Tables) -> Result<Tables, String> {
    // Level 2 has only the second damage stat, so the first gets a zero.
    let row = |set: usize, level: i32, requirement: f32, stats: (&[usize], &[f32], &[usize])| {
        let (float_stats, values, bases) = stats;
        let crit = if set == 0 { 600 } else { 0 };
        let effectiveness = if set == 0 { 2500 } else { 0 };
        let interpolations = vec![3; float_stats.len()];
        let booleans: &[usize] = if level == 1 && set == 0 { &[3] } else { &[] };
        vec![
            k(set),
            i(level),
            f(requirement),
            i(crit),
            i(0),
            i(0),
            i(effectiveness),
            keys(float_stats),
            floats(values),
            keys(bases),
            keys(&[]),
            ints(&[]),
            keys(booleans),
            ints(&interpolations),
        ]
    };
    tables.add(
        "GrantedEffectStatSetsPerLevel",
        &[
            col("GrantedEffectStatSets", Key),
            col("GemLevel", Int),
            col("PlayerLevelReq", Float),
            col("AttackCritChance", Int),
            col("OffhandCritChance", Int),
            col("BaseMultiplier", Int),
            col("DamageEffectiveness", Int),
            list("FloatStats", Key),
            list("FloatStatsValues", Float),
            list("InterpolationBases", Key),
            list("AdditionalStats", Key),
            list("AdditionalStatsValues", Int),
            list("AdditionalBooleanStats", Key),
            list("StatInterpolations", Int),
        ],
        &[
            row(0, 1, 1.0, (&[0, 1], &[0.8, 1.2], &[0, 1])),
            row(0, 2, 2.0, (&[1], &[1.5], &[1])),
            row(1, 1, 3.0, (&[], &[], &[])),
        ],
    )
}

const TEMPLATE: &str = "-- header
return function(skills, mod, flag, skill)
#skill FireBurst
#flags spell area
\tstatMap = {
\t},
#baseMod skill(\"radius\", 10)
#mods

#skill SupportBlast
#mods
end
";

const SKILLS: &str = r#"-- This file is automatically generated, do not edit!
-- header
return function(skills, mod, flag, skill)
skills["FireBurst"] = {
	name = "Fire Burst",
	baseTypeName = "Fire Burst",
	flavourText = {"Burn.", "\"All\"", },
	color = 3,
	baseEffectiveness = 1.5,
	description = "Deals \"fire\"\ndamage.",
	skillTypes = { [SkillType.Spell] = true, [SkillType.Area] = true, },
	statDescriptionScope = "skill_stat_descriptions",
	castTime = 0.75,
	statMap = {
	},
	baseFlags = {
		spell = true,
		area = true,
	},
	baseMods = {
		skill("radius", 10),
	},
	qualityStats = {
		{ "fire_burst_quality", 1.5 },
	},
	constantStats = {
		{ "base_skill_effect_duration", 4000 },
	},
	stats = {
		"spell_minimum_base_fire_damage",
		"spell_maximum_base_fire_damage",
		"is_area_damage",
		"active_skill_base_radius_+",
	},
	notMinionStat = {
		"spell_minimum_base_fire_damage",
		"spell_maximum_base_fire_damage",
	},
	levels = {
		[1] = { 0.80000001192093, 0.60000002384186, critChance = 6, damageEffectiveness = 1.25, levelRequirement = 1, statInterpolation = { 3, 3, }, cost = { Mana = 5, }, },
		[2] = { 0, 0.75, cooldown = 0.5, critChance = 6, damageEffectiveness = 1.25, levelRequirement = 2, statInterpolation = { 0, 3, }, cost = { Mana = 6, }, },
	},
}
skills["SupportBlast"] = {
	name = "Blast",
	description = "Supports spells.",
	color = 1,
	support = true,
	requireSkillTypes = { SkillType.Spell, },
	addSkillTypes = { SkillType.Triggered, },
	excludeSkillTypes = { SkillType.Damage, },
	isTrigger = true,
	supportGemsOnly = true,
	weaponTypes = {
		["Bow"] = true,
		["Wand"] = true,
	},
	statDescriptionScope = "gem_stat_descriptions",
	stats = {
	},
	levels = {
		[1] = { levelRequirement = 3, manaMultiplier = 30, },
	},
}end
"#;

const GEMS: &str = r#"-- This file is automatically generated, do not edit!
-- Gem data (c) Grinding Gear Games

return {
	["Metadata/Items/Gems/SkillGemFireBurst"] = {
		name = "Fire Burst",
		baseTypeName = "Fire Burst",
		gameId = "Metadata/Items/Gems/SkillGemFireBurst",
		variantId = "FireBurst",
		grantedEffectId = "FireBurst",
		tags = {
			spell = true,
			area = true,
		},
		tagString = "Spell, AoE",
		reqStr = 0,
		reqDex = 0,
		reqInt = 100,
		naturalMaxLevel = 3,
	},
	["Metadata/Items/Gems/SkillGemSupportBlast"] = {
		name = "Blast",
		gameId = "Metadata/Items/Gems/SupportGemBlast",
		variantId = "SupportBlast",
		grantedEffectId = "SupportBlast",
		tags = {
			support = true,
		},
		tagString = "Support",
		reqStr = 50,
		reqDex = 0,
		reqInt = 0,
		naturalMaxLevel = 3,
	},
}"#;

#[test]
fn a_skill_and_a_support_export_as_upstream_writes_them() -> Result<(), String> {
    let dat = level_tables(gem_tables(effect_tables(skill_tables()?)?)?)?.dat();
    let mut directives = Poe1Skills::new(&dat, "");
    let (skills, gems) = export(Game::Poe1, TEMPLATE, &mut directives, &dat, &GEM_LIST)?;
    assert_eq!(skills, SKILLS);
    assert_eq!(gems, GEMS);
    Ok(())
}
