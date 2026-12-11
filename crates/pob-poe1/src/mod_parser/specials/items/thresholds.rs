//! Jewels that need an amount of an attribute in radius (`jewelThresholdFuncs`).

use pob_core::mod_db::{KeywordFlags, Mod, ModFlags, ModValue};

use crate::mod_parser::modifier::{
    ModFields, base, enemy, flag, inc, minion, more, over, skill_mod, wrapped,
};
use crate::mod_parser::skill_type::RANDOM_ELEMENT;
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    TagFields, cond, distance_ramp, enemy_cond, global_effect, mult, per_stat, skill, skill_exact,
    skill_id, skill_parts, skill_type, skills,
};

/// A modifier that a jewel adds if the passives in its radius have enough of `attributes`.
fn with_attributes(attributes: &str, inner: Mod) -> Vec<Mod> {
    let mut m = wrapped("JewelThreshold", inner);
    if let ModValue::ListEntry(entry) = &mut m.value {
        entry.insert("attributes".to_owned(), ModValue::from(attributes));
    }
    vec![m]
}

fn with_str(inner: Mod) -> Vec<Mod> {
    with_attributes("Str", inner)
}

fn with_dex(inner: Mod) -> Vec<Mod> {
    with_attributes("Dex", inner)
}

fn with_int(inner: Mod) -> Vec<Mod> {
    with_attributes("Int", inner)
}

pub(super) static THRESHOLDS: &[Special] = &[
    (
        "with at least 40 dexterity in radius, frost blades melee damage penetrates 15%% cold resistance",
        |_| {
            with_dex(
                base("ColdPenetration", 15.0)
                    .flags(ModFlags::MELEE)
                    .tag(skill("Frost Blades")),
            )
        },
    ),
    (
        "with at least 40 dexterity in radius, melee damage dealt by frost blades penetrates 15%% cold resistance",
        |_| {
            with_dex(
                base("ColdPenetration", 15.0)
                    .flags(ModFlags::MELEE)
                    .tag(skill("Frost Blades")),
            )
        },
    ),
    (
        "with at least 40 dexterity in radius, frost blades has 25%% increased projectile speed",
        |_| with_dex(inc("ProjectileSpeed", 25.0).tag(skill("Frost Blades"))),
    ),
    (
        "with at least 40 dexterity in radius, ice shot has 25%% increased area of effect",
        |_| with_dex(inc("AreaOfEffect", 25.0).tag(skill_exact("Ice Shot"))),
    ),
    (
        "ice shot pierces 5 additional targets with 40 dexterity in radius",
        |_| with_dex(base("PierceCount", 5.0).tag(skill_exact("Ice Shot"))),
    ),
    (
        "with at least 40 dexterity in radius, ice shot pierces 3 additional targets",
        |_| with_dex(base("PierceCount", 3.0).tag(skill_exact("Ice Shot"))),
    ),
    (
        "with at least 40 dexterity in radius, ice shot pierces 5 additional targets",
        |_| with_dex(base("PierceCount", 5.0).tag(skill_exact("Ice Shot"))),
    ),
    (
        "with at least 40 intelligence in radius, frostbolt fires 2 additional projectiles",
        |_| with_int(base("ProjectileCount", 2.0).tag(skill_exact("Frostbolt"))),
    ),
    (
        "with at least 40 intelligence in radius, rolling magma fires an additional projectile",
        |_| with_int(base("ProjectileCount", 1.0).tag(skill_exact("Rolling Magma"))),
    ),
    (
        "with at least 40 intelligence in radius, rolling magma has 10%% increased area of effect per chain",
        |_| {
            with_int(
                inc("AreaOfEffect", 10.0)
                    .tag(skill_exact("Rolling Magma"))
                    .tag(per_stat("Chain")),
            )
        },
    ),
    (
        "with at least 40 intelligence in radius, rolling magma deals 40%% more damage per chain",
        |_| {
            with_int(
                more("Damage", 40.0)
                    .tag(skill_exact("Rolling Magma"))
                    .tag(per_stat("Chain")),
            )
        },
    ),
    (
        "with at least 40 intelligence in radius, rolling magma deals 50%% less damage",
        |_| with_int(more("Damage", -50.0).tag(skill_exact("Rolling Magma"))),
    ),
    (
        "with at least 40 dexterity in radius, shrapnel shot has 25%% increased area of effect",
        |_| with_dex(inc("AreaOfEffect", 25.0).tag(skill_exact("Shrapnel Shot"))),
    ),
    (
        "with at least 40 dexterity in radius, shrapnel shot's cone has a 50%% chance to deal double damage",
        |_| {
            with_dex(
                base("DoubleDamageChance", 50.0)
                    .tag(skill_exact("Shrapnel Shot"))
                    .tag(skill_parts(&[2])),
            )
        },
    ),
    (
        "with at least 40 dexterity in radius, galvanic arrow deals 50%% increased area damage",
        |_| {
            with_dex(
                inc("Damage", 50.0)
                    .tag(skill("Galvanic Arrow"))
                    .tag(skill_parts(&[2])),
            )
        },
    ),
    (
        "with at least 40 dexterity in radius, galvanic arrow has 25%% increased area of effect",
        |_| with_dex(inc("AreaOfEffect", 25.0).tag(skill("Galvanic Arrow"))),
    ),
    (
        "with at least 40 intelligence in radius, freezing pulse fires 2 additional projectiles",
        |_| with_int(base("ProjectileCount", 2.0).tag(skill_exact("Freezing Pulse"))),
    ),
    (
        "with at least 40 intelligence in radius, 25%% increased freezing pulse damage if you've shattered an enemy recently",
        |_| {
            with_int(
                inc("Damage", 25.0)
                    .tag(skill_exact("Freezing Pulse"))
                    .tag(cond("ShatteredEnemyRecently")),
            )
        },
    ),
    (
        "with at least 40 dexterity in radius, ethereal knives fires 10 additional projectiles",
        |_| with_dex(base("ProjectileCount", 10.0).tag(skill("Ethereal Knives"))),
    ),
    (
        "with at least 40 dexterity in radius, ethereal knives fires 5 additional projectiles",
        |_| with_dex(base("ProjectileCount", 5.0).tag(skill("Ethereal Knives"))),
    ),
    (
        "with at least 40 strength in radius, molten strike fires 2 additional projectiles",
        |_| with_str(base("ProjectileCount", 2.0).tag(skill("Molten Strike"))),
    ),
    (
        "with at least 40 strength in radius, molten strike has 25%% increased area of effect",
        |_| with_str(inc("AreaOfEffect", 25.0).tag(skill("Molten Strike"))),
    ),
    (
        "with at least 40 strength in radius, molten strike projectiles chain %+1 time",
        |_| with_str(base("ChainCountMax", 1.0).tag(skill("Molten Strike"))),
    ),
    (
        "with at least 40 strength in radius, molten strike fires 50%% less projectiles",
        |_| with_str(more("ProjectileCount", -50.0).tag(skill("Molten Strike"))),
    ),
    (
        "with at least 40 strength in radius, 25%% of glacial hammer physical damage converted to cold damage",
        |_| with_str(base("SkillPhysicalDamageConvertToCold", 25.0).tag(skill("Glacial Hammer"))),
    ),
    (
        "with at least 40 strength in radius, heavy strike has a 20%% chance to deal double damage",
        |_| with_str(base("DoubleDamageChance", 20.0).tag(skill_exact("Heavy Strike"))),
    ),
    (
        "with at least 40 strength in radius, heavy strike has a 20%% chance to deal double damage%.",
        |_| with_str(base("DoubleDamageChance", 20.0).tag(skill_exact("Heavy Strike"))),
    ),
    (
        "with at least 40 strength in radius, cleave has %+1 to radius per nearby enemy, up to %+10",
        |_| {
            with_str(
                base("AreaOfEffect", 1.0)
                    .tag(mult("NearbyEnemies").limit(10.0))
                    .tag(skill("Cleave")),
            )
        },
    ),
    (
        "with at least 40 strength in radius, cleave has %+([%%d%%.]+) metres to radius per nearby enemy, up to a maximum of %+1 metre",
        |_| {
            with_str(
                base("AreaOfEffect", 1.0)
                    .tag(mult("NearbyEnemies").limit(10.0))
                    .tag(skill("Cleave")),
            )
        },
    ),
    (
        "with at least 40 strength in radius, cleave grants fortify on hit",
        |_| with_str(skill_mod(flag("Condition:Fortified")).tag(skill("Cleave"))),
    ),
    (
        "with at least 40 strength in radius, hits with cleave fortify",
        |_| with_str(skill_mod(flag("Condition:Fortified")).tag(skill("Cleave"))),
    ),
    (
        "with at least 40 dexterity in radius, dual strike has a 20%% chance to deal double damage with the main%-hand weapon",
        |_| {
            with_dex(
                base("DoubleDamageChance", 20.0)
                    .tag(skill("Dual Strike"))
                    .tag(cond("MainHandAttack")),
            )
        },
    ),
    (
        "with at least 40 dexterity in radius, dual strike has (%d+)%% increased attack speed while wielding a claw",
        |c| {
            with_dex(
                inc("Speed", c.num(1))
                    .tag(skill("Dual Strike"))
                    .tag(cond("UsingClaw")),
            )
        },
    ),
    (
        "with at least 40 dexterity in radius, dual strike has %+(%d+)%% to critical strike multiplier while wielding a dagger",
        |c| {
            with_dex(
                base("CritMultiplier", c.num(1))
                    .tag(skill("Dual Strike"))
                    .tag(cond("UsingDagger")),
            )
        },
    ),
    (
        "with at least 40 dexterity in radius, dual strike has (%d+)%% increased accuracy rating while wielding a sword",
        |c| {
            with_dex(
                inc("Accuracy", c.num(1))
                    .tag(skill("Dual Strike"))
                    .tag(cond("UsingSword")),
            )
        },
    ),
    (
        "with at least 40 dexterity in radius, dual strike hits intimidate enemies for 4 seconds while wielding an axe",
        |_| with_dex(enemy(flag("Condition:Intimidated")).tag(cond("UsingAxe"))),
    ),
    (
        "with at least 40 intelligence in radius, raised zombies' slam attack has 100%% increased cooldown recovery speed",
        |_| {
            with_int(minion(
                inc("CooldownRecovery", 100.0).tag(skill_id("ZombieSlam")),
            ))
        },
    ),
    (
        "with at least 40 intelligence in radius, raised zombies' slam attack deals 30%% increased damage",
        |_| with_int(minion(inc("Damage", 30.0).tag(skill_id("ZombieSlam")))),
    ),
    (
        "with at least 40 dexterity in radius, viper strike deals 2%% increased attack damage for each poison on the enemy",
        |_| {
            with_dex(
                inc("Damage", 2.0)
                    .flags(ModFlags::ATTACK)
                    .tag(skill("Viper Strike"))
                    .tag(mult("PoisonStack").actor("enemy")),
            )
        },
    ),
    (
        "with at least 40 dexterity in radius, viper strike deals 2%% increased damage with hits and poison for each poison on the enemy",
        |_| {
            with_dex(
                inc("Damage", 2.0)
                    .keywords(KeywordFlags::HIT | KeywordFlags::POISON)
                    .tag(skill("Viper Strike"))
                    .tag(mult("PoisonStack").actor("enemy")),
            )
        },
    ),
    (
        "with at least 40 intelligence in radius, spark fires 2 additional projectiles",
        |_| with_int(base("ProjectileCount", 2.0).tag(skill("Spark"))),
    ),
    (
        "with at least 40 intelligence in radius, blight has 50%% increased hinder duration",
        |_| with_int(inc("SecondaryDuration", 50.0).tag(skill("Blight"))),
    ),
    (
        "with at least 40 intelligence in radius, enemies hindered by blight take 25%% increased chaos damage",
        |_| {
            with_int(
                skill_mod(inc("ChaosDamageTaken", 25.0).tag(global_effect("Debuff", "Hinder")))
                    .tag(skill("Blight"))
                    .tag(enemy_cond("Hindered")),
            )
        },
    ),
    (
        "with 40 intelligence in radius, 20%% of glacial cascade physical damage converted to cold damage",
        |_| with_int(base("SkillPhysicalDamageConvertToCold", 20.0).tag(skill("Glacial Cascade"))),
    ),
    (
        "with at least 40 intelligence in radius, 20%% of glacial cascade physical damage converted to cold damage",
        |_| with_int(base("SkillPhysicalDamageConvertToCold", 20.0).tag(skill("Glacial Cascade"))),
    ),
    (
        "with 40 total intelligence and dexterity in radius, elemental hit and wild strike deal 50%% less fire damage",
        |_| {
            with_attributes(
                "IntDex",
                more("FireDamage", -50.0).tag(skills(&["Elemental Hit", "Wild Strike"])),
            )
        },
    ),
    (
        "with 40 total strength and intelligence in radius, elemental hit and wild strike deal 50%% less cold damage",
        |_| {
            with_attributes(
                "StrInt",
                more("ColdDamage", -50.0).tag(skills(&["Elemental Hit", "Wild Strike"])),
            )
        },
    ),
    (
        "with 40 total dexterity and strength in radius, elemental hit and wild strike deal 50%% less lightning damage",
        |_| {
            with_attributes(
                "DexStr",
                more("LightningDamage", -50.0).tag(skills(&["Elemental Hit", "Wild Strike"])),
            )
        },
    ),
    (
        "with 40 total intelligence and dexterity in radius, prismatic skills deal 50%% less fire damage",
        |_| {
            with_attributes(
                "IntDex",
                more("FireDamage", -50.0).tag(skill_type(RANDOM_ELEMENT)),
            )
        },
    ),
    (
        "with 40 total strength and intelligence in radius, prismatic skills deal 50%% less cold damage",
        |_| {
            with_attributes(
                "StrInt",
                more("ColdDamage", -50.0).tag(skill_type(RANDOM_ELEMENT)),
            )
        },
    ),
    (
        "with 40 total dexterity and strength in radius, prismatic skills deal 50%% less lightning damage",
        |_| {
            with_attributes(
                "DexStr",
                more("LightningDamage", -50.0).tag(skill_type(RANDOM_ELEMENT)),
            )
        },
    ),
    (
        "with 40 total dexterity and strength in radius, spectral shield throw chains %+4 times",
        |_| {
            with_attributes(
                "DexStr",
                base("ChainCountMax", 4.0).tag(skill("Spectral Shield Throw")),
            )
        },
    ),
    (
        "with 40 total dexterity and strength in radius, spectral shield throw fires 75%% less shard projectiles",
        |_| {
            with_attributes(
                "DexStr",
                more("ProjectileCount", -75.0).tag(skill("Spectral Shield Throw")),
            )
        },
    ),
    (
        "with at least 40 intelligence in radius, blight inflicts withered for 2 seconds",
        |_| with_int(skill_mod(flag("Condition:CanWither")).tag(skill("Blight"))),
    ),
    (
        "with at least 40 intelligence in radius, blight has 30%% reduced cast speed",
        |_| with_int(inc("Speed", -30.0).tag(skill("Blight"))),
    ),
    (
        "with at least 40 intelligence in radius, fireball cannot ignite",
        |_| with_int(skill_mod(flag("CannotIgnite")).tag(skill_exact("Fireball"))),
    ),
    (
        "with at least 40 intelligence in radius, fireball has %+(%d+)%% chance to inflict scorch",
        |c| with_int(base("EnemyScorchChance", c.num(1)).tag(skill_exact("Fireball"))),
    ),
    (
        "with at least 40 intelligence in radius, discharge has 60%% less area of effect",
        |_| with_int(more("AreaOfEffect", -60.0).tag(skill("Discharge"))),
    ),
    (
        "with at least 40 intelligence in radius, discharge cooldown is 250 ms",
        |_| with_int(over("CooldownRecovery", 0.25).tag(skill("Discharge"))),
    ),
    (
        "with at least 40 intelligence in radius, discharge deals 60%% less damage",
        |_| with_int(more("Damage", -60.0).tag(skill("Discharge"))),
    ),
    (
        "with at least 40 intelligence in radius, (%d+)%% of damage taken recouped as mana if you've warcried recently",
        |c| with_int(base("ManaRecoup", c.num(1)).tag(cond("UsedWarcryRecently"))),
    ),
    (
        "with at least 40 intelligence in radius, fireball projectiles gain radius as they travel farther, up to %+(%d+) radius",
        |c| with_int(base("AreaOfEffect", c.num(1)).tag(distance_ramp(&[(0.0, 0.0), (50.0, 1.0)]))),
    ),
    (
        "with at least 40 intelligence in radius, projectiles gain radius as they travel farther, up to a maximum of %+([%d%.]+) metres? to radius",
        |c| {
            with_int(
                base("AreaOfEffect", c.num(1) * 10.0)
                    .tag(distance_ramp(&[(0.0, 0.0), (50.0, 1.0)])),
            )
        },
    ),
    (
        "with at least 40 intelligence in radius, raised spectres have a 50%% chance to gain soul eater for 20 seconds on kill",
        |_| {
            [
                with_int(minion(flag("Condition:CanHaveSoulEater")).tag(skill("Raise Spectre"))),
                with_int(flag("Condition:MinionCanHaveSoulEater")),
            ]
            .concat()
        },
    ),
];
