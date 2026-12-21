//! The `PoE` 2 export of a skill gem with two stat sets: a stat that the second level adds, a
//! constant stat that the second stat set removes, and inferred base flags.

use pob_core::Game;
use pob_game_files::ColumnType::{Bool, Float, Int, Key, String as Text};

use super::super::poe2::{GEM_LIST, Poe2Skills};
use super::super::template::Directives;
use super::tables::prelude::*;

const MIN: usize = 0;
const MAX: usize = 1;
const LATE: usize = 2;
const AREA: usize = 3;
const DURATION: usize = 4;
const EXPLODE: usize = 5;
const QUALITY: usize = 6;

fn skill_tables() -> Result<Tables, String> {
    let tables = add_stats(
        Tables::default(),
        &[
            ("spell_minimum_base_cold_damage", false),
            ("spell_maximum_base_cold_damage", false),
            ("ice_blast_late_stat", false),
            ("is_area_damage", false),
            ("base_skill_effect_duration", false),
            ("explosion_minimum_cold_damage", false),
            ("ice_blast_quality", false),
        ],
    )?;
    let tables = add_ids(
        tables,
        "ActiveSkillType",
        &["Spell", "Area", "Hit", "Duration"],
    )?;
    let tables = add_ids(tables, "VirtualStatContextFlags", &[])?;
    let tables = add_ids(tables, "ItemExperienceTypes", &["Gem"])?;
    tables
        .add(
            "ActiveSkills",
            &[
                col("Id", Text),
                col("DisplayName", Text),
                col("Description", Text),
                col("Icon", Text),
                list("SkillTypes", Key),
                list("MinionSkillTypes", Key),
                col("WeaponRestrictions", Key),
                col("SkillTotem", Int),
                col("StatDescription", Text),
                list("StatContextFlags", Key),
            ],
            &[vec![
                s("ice_blast"),
                s("Ice Blast"),
                s("Blasts ice."),
                s("Art/Ice.dds"),
                keys(&[0, 1, 2, 3]),
                keys(&[]),
                null(),
                i(25),
                s("Data/StatDescriptions/specific_skill_stat_descriptions/ice_blast/ice_blast_statset_0.csd"),
                keys(&[]),
            ]],
        )?
        .add(
            "GrantedEffectLabels",
            &[col("Id", Text), col("Label", Text)],
            &[vec![s("Explosion"), s("Explosion")]],
        )?
        .add(
            "GrantedEffectStatSets",
            &[
                col("Id", Text),
                col("LabelType", Key),
                list("ImplicitStats", Key),
                list("ConstantStats", Key),
                list("ConstantStatsValues", Int),
                col("BaseEffectiveness", Float),
                col("IncrementalEffectiveness", Float),
                col("DamageIncrementalEffectiveness", Float),
                list("RemoveStats", Key),
                col("UseSetAttackMulti", Bool),
            ],
            &[
                vec![
                    s("IceBlastPlayer"),
                    null(),
                    keys(&[AREA]),
                    keys(&[DURATION]),
                    ints(&[2000]),
                    f(2.0),
                    f(0.25),
                    f(0.0),
                    keys(&[]),
                    b(false),
                ],
                vec![
                    s("IceBlastExplosionPlayer"),
                    k(0),
                    keys(&[]),
                    keys(&[]),
                    ints(&[]),
                    f(1.0),
                    f(0.0),
                    f(0.0),
                    keys(&[DURATION]),
                    b(false),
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
            col("CastTime", Int),
            col("CannotBeSupported", Bool),
            col("ActiveSkill", Key),
            list("CostType", Key),
            list("AdditionalStatSets", Key),
        ],
        &[vec![
            s("IceBlastPlayer"),
            b(false),
            i(800),
            b(false),
            k(0),
            keys(&[0]),
            keys(&[1]),
        ]],
    )
}

fn gem_tables(tables: Tables) -> Result<Tables, String> {
    add_gem_tags(tables, &[("spell", "Spell"), ("area", "AoE")])?
        .add(
            "GemEffects",
            &[
                col("Id", Text),
                col("Name", Text),
                col("GrantedEffect", Key),
                col("Description", Text),
                col("SecondarySupportName", Text),
                list("Tags", Key),
                list("AdditionalGrantedEffects", Key),
                list("GrantedEffectDisplayOrder", Int),
            ],
            &[vec![
                s("IceBlastPlayer"),
                s("Ice Blast of Shards"),
                k(0),
                s(""),
                s(""),
                keys(&[0, 1]),
                keys(&[]),
                ints(&[0, 1]),
            ]],
        )?
        .add(
            "BaseItemTypes",
            &[col("Id", Text), col("Name", Text)],
            &[vec![
                s("Metadata/Items/Gem/SkillGemIceBlast"),
                s("Ice Blast"),
            ]],
        )?
        .add(
            "ItemExperiencePerLevel",
            &[col("ItemExperienceType", Key), col("PlayerLevel", Int)],
            &[vec![k(0), i(3)], vec![k(0), i(1)]],
        )?
        .add(
            "SkillGems",
            &[skill_gem_columns("GemEffects"), vec![col("Tier", Int)]].concat(),
            &[vec![
                k(0),
                i(0),
                i(0),
                i(60),
                b(false),
                b(false),
                k(0),
                keys(&[0]),
                i(1),
            ]],
        )
}

/// The `GrantedEffectsPerLevel` columns that the test leaves at zero.
const ZERO_LEVEL_VALUES: [&str; 10] = [
    "SpiritReservation",
    "AttackSpeedMultiplier",
    "AttackTime",
    "AdditionalAttackTime",
    "Cooldown",
    "PvPDamageMultiplier",
    "StoredUses",
    "VaalSouls",
    "VaalStoredUses",
    "SoulGainPreventionDuration",
];

fn level_tables(tables: Tables) -> Result<Tables, String> {
    let mut columns = vec![
        col("GrantedEffect", Key),
        col("Level", Int),
        list("CostAmounts", Int),
        col("ReservationMultiplier", Int),
        col("CostMultiplier", Int),
    ];
    columns.extend(int_columns(&ZERO_LEVEL_VALUES));
    let level = |level: i32, mana: i32| {
        [
            vec![k(0), i(level), ints(&[mana]), i(100), i(100)],
            zeros(&ZERO_LEVEL_VALUES),
        ]
        .concat()
    };
    add_costs(tables)?
        .add(
            "GrantedEffectsPerLevel",
            &columns,
            &[level(1, 8), level(2, 9)],
        )?
        .add(
            "GrantedEffectQualityStats",
            &[
                col("GrantedEffect", Key),
                list("GrantedStats", Key),
                list("StatValues", Int),
                list("StatSetIndex", Int),
                list("AltStats", Key),
                list("AltStatValues", Int),
                list("AltStatSetIndex", Int),
            ],
            &[vec![
                k(0),
                keys(&[QUALITY]),
                ints(&[500]),
                ints(&[0, 1]),
                keys(&[]),
                ints(&[]),
                ints(&[]),
            ]],
        )
}

/// The rows of a stat set level: the float stats and values, and the additional stats and
/// values.
type StatRowValues<'v> = (&'v [usize], &'v [f32], &'v [usize], &'v [i32]);

fn stat_level_tables(tables: Tables) -> Result<Tables, String> {
    let row = |set: usize, level: i32, crit: i32, stats: StatRowValues<'_>| {
        let (float_stats, values, additional, additional_values) = stats;
        vec![
            k(set),
            keys(&[0]),
            i(level),
            i(crit),
            i(0),
            i(0),
            f(if level == 1 { 1.0 } else { 2.0 }),
            ints(&[]),
            keys(float_stats),
            floats(values),
            ints(&vec![3; float_stats.len()]),
            keys(&vec![0; float_stats.len()]),
            keys(additional),
            ints(additional_values),
            keys(&[]),
        ]
    };
    tables.add(
        "GrantedEffectStatSetsPerLevel",
        &[
            col("GrantedEffectStatSets", Key),
            list("GrantedEffect", Key),
            col("GemLevel", Int),
            col("AttackCritChance", Int),
            col("OffhandCritChance", Int),
            col("BaseMultiplier", Int),
            col("ActorLevel", Float),
            list("BaseResolvedValues", Int),
            list("FloatStats", Key),
            list("FloatStatsValues", Float),
            list("StatInterpolations", Int),
            list("InterpolationBases", Key),
            list("AdditionalStats", Key),
            list("AdditionalStatsValues", Int),
            list("AdditionalBooleanStats", Key),
        ],
        &[
            row(0, 1, 0, (&[MIN, MAX], &[10.0, 20.0], &[], &[])),
            row(0, 2, 0, (&[MIN, MAX], &[12.0, 24.0], &[LATE], &[5])),
            row(1, 1, 100, (&[EXPLODE], &[7.0], &[], &[])),
            row(1, 2, 100, (&[EXPLODE], &[9.0], &[], &[])),
        ],
    )
}

const TEMPLATE: &str = "return function(skills, mod, flag, skill)
#skill IceBlastPlayer
#set IceBlastPlayer
#flags auto
#mods
#set IceBlastExplosionPlayer
#flags auto -duration hit=false
infoMessage = \"Damage of every explosion\",
#baseMod skill(\"radius\", 12)
#mods
#skillEnd
end
";

#[test]
fn stat_sets_merge_the_first_set_and_infer_flags_as_upstream_does() -> Result<(), String> {
    let tables = level_tables(gem_tables(effect_tables(skill_tables()?)?)?)?;
    let dat = stat_level_tables(tables)?
        .add("ModGrantedSkills", &[col("SkillGem", Key)], &[])?
        .add("CharacterSkillDisplayMods", &[col("SkillGem", Key)], &[])?
        .add("ItemInherentSkills", &[list("Skill", Key)], &[])?
        .add("PassiveSkills", &[col("GrantedSkill", Key)], &[])?
        .dat();
    let mut directives = Poe2Skills::new(&dat)?;
    directives.start_template("act_int");
    let actual = export(Game::Poe2, TEMPLATE, &mut directives, &dat, &GEM_LIST)?;
    super::tables::assert_export(&actual, include_str!("fixtures/poe2.json"))?;
    Ok(())
}
