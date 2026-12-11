//! Traps, mines, hazards, and totems.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag};

use crate::mod_parser::modifiers::{base, capitalize, enemy, flag, inc};
use crate::mod_parser::tags::{
    TagFields, condition, global_limit, multiplier, per_stat, percent_stat, skill_type,
};

special_lines! {
    /// Traps, mines, hazards, and totems.
    pub(in crate::mod_parser) static TRAPS_AND_TOTEMS |c| {
        "traps and mines deal (%d+)%-(%d+) additional physical damage" => [
            base("PhysicalMin", c.num(1))
                .with_keyword_flags(KeywordFlags::TRAP | KeywordFlags::MINE),
            base("PhysicalMax", c.num(2))
                .with_keyword_flags(KeywordFlags::TRAP | KeywordFlags::MINE),
        ],
        "traps and mines deal (%d+) to (%d+) additional physical damage" => [
            base("PhysicalMin", c.num(1))
                .with_keyword_flags(KeywordFlags::TRAP | KeywordFlags::MINE),
            base("PhysicalMax", c.num(2))
                .with_keyword_flags(KeywordFlags::TRAP | KeywordFlags::MINE),
        ],
        "each mine applies (%d+)%% increased damage taken to enemies near it, up to (%d+)%%" => [
            enemy(inc("DamageTaken", c.num(1)).with_tag(multiplier("ActiveMineCount").limit(c.num(2) / c.num(1)))),
        ],
        "each mine applies (%d+)%% reduced damage dealt to enemies near it, up to (%d+)%%" => [
            enemy(inc("Damage", -c.num(1)).with_tag(multiplier("ActiveMineCount").limit(c.num(2) / c.num(1)))),
        ],
        "stormblast, icicle and pyroclast mine have (%d+)%% increased aura effect" => [
            inc("AuraEffect", c.num(1))
                .with_keyword_flags(KeywordFlags::MINE)
                .with_tag(ModTag::skill_name(&["Stormblast Mine", "Icicle Mine", "Pyroclast Mine"])),
        ],
        "stormblast, icicle and pyroclast mine deal no damage" => [
            flag("DealNoLightning")
                .with_tag(ModTag::skill_name(&["Stormblast Mine", "Icicle Mine", "Pyroclast Mine"])),
            flag("DealNoCold")
                .with_tag(ModTag::skill_name(&["Stormblast Mine", "Icicle Mine", "Pyroclast Mine"])),
            flag("DealNoFire")
                .with_tag(ModTag::skill_name(&["Stormblast Mine", "Icicle Mine", "Pyroclast Mine"])),
            flag("DealNoChaos")
                .with_tag(ModTag::skill_name(&["Stormblast Mine", "Icicle Mine", "Pyroclast Mine"])),
            flag("DealNoPhysical")
                .with_tag(ModTag::skill_name(&["Stormblast Mine", "Icicle Mine", "Pyroclast Mine"])),
        ],
        "can have up to (%d+) additional traps? placed at a time" => [
            base("ActiveTrapLimit", c.num(1)),
        ],
        "can have (%d+) fewer traps placed at a time" => [base("ActiveTrapLimit", -c.num(1))],
        "can have up to (%d+) additional remote mines? placed at a time" => [
            base("ActiveMineLimit", c.num(1)),
        ],
        "throw an additional trap" => [base("TrapThrowCount", 1.0)],
        "(%d+)%% chance to throw up to (%d+) additional traps?" => [
            base("TrapThrowCount", c.num(2) * c.num(1) / 100.0),
        ],
        "throw an additional mine" => [base("MineThrowCount", 1.0)],
        "(%d+)%% chance to throw up to (%d+) additional mines?" => [
            base("MineThrowCount", c.num(2) * c.num(1) / 100.0),
        ],
        "(%d+)%% chance to throw up to (%d+) additional traps? or mines?" => [
            base("TrapThrowCount", c.num(2) * c.num(1) / 100.0),
            base("MineThrowCount", c.num(2) * c.num(1) / 100.0),
        ],
        "(%d+)%% increased damage for each hazard triggered recently, up to (%d+)%%" => [
            inc("Damage", c.num(1))
                .with_tag(multiplier("HazardsTriggeredRecently"))
                .with_tag(global_limit(c.num(2), "DmgPerHazardRecently")),
        ],
        "hazards have (%d+)%% chance to rearm after they are triggered" => [
            base("HazardRearmChance", c.num(1)).with_tag(skill_type("Hazard")),
        ],
        "can have up to (%d+) additional totems? summoned at a time" => [
            base("ActiveTotemLimit", c.num(1)),
        ],
        "attack skills can have (%d+) additional totems? summoned at a time" => [
            base("ActiveTotemLimit", c.num(1)).with_keyword_flags(KeywordFlags::ATTACK),
        ],
        "can [hs][au][vm][em]o?n? 1 additional siege ballista totem per (%d+) dexterity" => [
            base("ActiveBallistaLimit", 1.0)
                .with_tag(ModTag::skill_name(&["Siege Ballista"]))
                .with_tag(per_stat("Dex").div(c.num(1))),
        ],
        "totems fire (%d+) additional projectiles" => [
            base("ProjectileCount", c.num(1)).with_keyword_flags(KeywordFlags::TOTEM),
        ],
        "([%d%.]+)%% of damage dealt by y?o?u?r? ?totems is leeched to you as life" => [
            base("DamageLifeLeechToPlayer", c.num(1)).with_keyword_flags(KeywordFlags::TOTEM),
        ],
        "you can cast an additional brand" => [base("ActiveBrandLimit", 1.0)],
        "you can cast (%d+) additional brands" => [base("ActiveBrandLimit", c.num(1))],
        "(%d+)%% increased damage while you are wielding a bow and have a totem" => [
            inc("Damage", c.num(1))
                .with_tag(condition("HaveTotem"))
                .with_tag(condition("UsingBow")),
        ],
        "bow attacks consume (%d+)%% of your maximum life flask charges if possible to deal added physical damage equal to (%d+)%% of flask's life recovery amount" => [
            base("PhysicalMin", 1.0)
                .with_flags(ModFlags::ATTACK | ModFlags::BOW)
                .with_tag(percent_stat("LifeFlaskRecovery", c.num(2))),
            base("PhysicalMax", 1.0)
                .with_flags(ModFlags::ATTACK | ModFlags::BOW)
                .with_tag(percent_stat("LifeFlaskRecovery", c.num(2))),
        ],
        "each totem applies (%d+)%% increased damage taken to enemies near it" => [
            enemy(inc("DamageTaken", c.num(1)).with_tag(multiplier("TotemsSummoned"))),
        ],
        "each totem applies (%d+)%% increased damage taken to enemies in their presence" => [
            enemy(inc("DamageTaken", c.num(1)).with_tag(multiplier("TotemsSummoned"))),
        ],
        "totems gain %+(%d+)%% to (%w+) resistance" => [
            base(&format!("Totem{}Resist", capitalize(c.text(2))), c.num(1)),
        ],
        "totems gain %+(%d+)%% to all elemental resistances" => [
            base("TotemElementalResist", c.num(1)),
        ],
        "totems gain %+(%d+)%% to all maximum elemental resistances" => [
            base("TotemElementalResistMax", c.num(1)),
        ],
        "totems reserve (%d+) spirit each" => [
            flag("AncestralBond"),
            base("ExtraSpirit", c.num(1)).with_tag(skill_type("SummonsTotem")),
        ],
    }
}
