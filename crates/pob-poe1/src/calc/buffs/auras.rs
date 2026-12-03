//! Auras, heralds, and banners (`CalcPerform` buff and reservation stages).

use pob_core::mod_db::{EvalConfig, KeywordFlags, Mod, ModDB, ModFlags, ModStore, ModType};
use pob_data_gen::constants::GameConstantsBundle;

use super::gems::{self, GemEffect, GemGroup};
use crate::calc::modlib::{round, scale_value};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const AURA_EFFECT: [&str; 6] = [
    "AuraEffect",
    "BuffEffect",
    "BuffEffectOnSelf",
    "AuraEffectOnSelf",
    "AuraBuffEffect",
    "SkillAuraEffectOnSelf",
];

/// `statMap` entry of an aura skill.
struct BuffStat {
    stat: &'static str,
    name: &'static str,
    kind: ModType,
    flags: ModFlags,
    keywords: KeywordFlags,
    div: f64,
}

const fn buff(stat: &'static str, name: &'static str, kind: ModType) -> BuffStat {
    BuffStat {
        stat,
        name,
        kind,
        flags: ModFlags::NONE,
        keywords: KeywordFlags::NONE,
        div: 1.0,
    }
}

const fn per_minute(mut entry: BuffStat) -> BuffStat {
    entry.div = 60.0;
    entry
}

const fn flagged(mut entry: BuffStat, flags: ModFlags, keywords: KeywordFlags) -> BuffStat {
    entry.flags = flags;
    entry.keywords = keywords;
    entry
}

const ATK: KeywordFlags = KeywordFlags::ATTACK;
const SPL: KeywordFlags = KeywordFlags::SPELL;
const NONE: KeywordFlags = KeywordFlags::NONE;

/// Buff stats of aura, herald, and banner skills (`statMap` with `GlobalEffect` tags).
const BUFF_STATS: &[BuffStat] = &[
    buff(
        "determination_aura_armour_+%_final",
        "Armour",
        ModType::More,
    ),
    buff(
        "base_physical_damage_reduction_rating",
        "Armour",
        ModType::Base,
    ),
    buff(
        "grace_aura_evasion_rating_+%_final",
        "Evasion",
        ModType::More,
    ),
    buff("base_evasion_rating", "Evasion", ModType::Base),
    buff("base_maximum_energy_shield", "EnergyShield", ModType::Base),
    buff(
        "energy_shield_recharge_rate_+%",
        "EnergyShieldRecharge",
        ModType::Inc,
    ),
    per_minute(buff(
        "base_life_regeneration_rate_per_minute",
        "LifeRegen",
        ModType::Base,
    )),
    per_minute(buff(
        "base_mana_regeneration_rate_per_minute",
        "ManaRegen",
        ModType::Base,
    )),
    buff("base_fire_damage_resistance_%", "FireResist", ModType::Base),
    buff(
        "base_maximum_fire_damage_resistance_%",
        "FireResistMax",
        ModType::Base,
    ),
    buff("base_cold_damage_resistance_%", "ColdResist", ModType::Base),
    buff(
        "base_maximum_cold_damage_resistance_%",
        "ColdResistMax",
        ModType::Base,
    ),
    buff(
        "base_lightning_damage_resistance_%",
        "LightningResist",
        ModType::Base,
    ),
    buff(
        "base_maximum_lightning_damage_resistance_%",
        "LightningResistMax",
        ModType::Base,
    ),
    buff(
        "base_resist_all_elements_%",
        "ElementalResist",
        ModType::Base,
    ),
    buff("base_movement_velocity_+%", "MovementSpeed", ModType::Inc),
    buff(
        "base_spell_suppression_chance_%",
        "SpellSuppressionChance",
        ModType::Base,
    ),
    buff("shield_spell_block_%", "SpellBlockChance", ModType::Base),
    buff("additional_block_%", "BlockChance", ModType::Base),
    buff("accuracy_rating", "Accuracy", ModType::Base),
    buff("accuracy_rating_+%", "Accuracy", ModType::Inc),
    buff(
        "skill_buff_grants_critical_strike_chance_+%",
        "CritChance",
        ModType::Inc,
    ),
    flagged(
        buff(
            "spell_critical_strike_chance_+%",
            "CritChance",
            ModType::Inc,
        ),
        ModFlags::SPELL,
        NONE,
    ),
    flagged(
        buff("attack_speed_+%_granted_from_skill", "Speed", ModType::Inc),
        ModFlags::ATTACK,
        NONE,
    ),
    flagged(
        buff("cast_speed_+%_granted_from_skill", "Speed", ModType::Inc),
        ModFlags::CAST,
        NONE,
    ),
    buff(
        "physical_damage_%_to_add_as_cold",
        "PhysicalDamageGainAsCold",
        ModType::Base,
    ),
    buff(
        "physical_damage_%_to_add_as_fire",
        "PhysicalDamageGainAsFire",
        ModType::Base,
    ),
    buff(
        "herald_of_purity_physical_damage_+%_final",
        "PhysicalDamage",
        ModType::More,
    ),
    flagged(
        buff(
            "spell_damage_aura_spell_damage_+%_final",
            "Damage",
            ModType::More,
        ),
        ModFlags::SPELL,
        NONE,
    ),
    flagged(
        buff(
            "wrath_aura_spell_lightning_damage_+%_final",
            "LightningDamage",
            ModType::More,
        ),
        ModFlags::SPELL,
        NONE,
    ),
    flagged(
        buff("attack_minimum_added_fire_damage", "FireMin", ModType::Base),
        ModFlags::NONE,
        ATK,
    ),
    flagged(
        buff("attack_maximum_added_fire_damage", "FireMax", ModType::Base),
        ModFlags::NONE,
        ATK,
    ),
    flagged(
        buff("spell_minimum_added_fire_damage", "FireMin", ModType::Base),
        ModFlags::NONE,
        SPL,
    ),
    flagged(
        buff("spell_maximum_added_fire_damage", "FireMax", ModType::Base),
        ModFlags::NONE,
        SPL,
    ),
    flagged(
        buff(
            "attack_minimum_added_lightning_damage",
            "LightningMin",
            ModType::Base,
        ),
        ModFlags::NONE,
        ATK,
    ),
    flagged(
        buff(
            "attack_maximum_added_lightning_damage",
            "LightningMax",
            ModType::Base,
        ),
        ModFlags::NONE,
        ATK,
    ),
    flagged(
        buff(
            "spell_minimum_added_lightning_damage",
            "LightningMin",
            ModType::Base,
        ),
        ModFlags::NONE,
        SPL,
    ),
    flagged(
        buff(
            "spell_maximum_added_lightning_damage",
            "LightningMax",
            ModType::Base,
        ),
        ModFlags::NONE,
        SPL,
    ),
    flagged(
        buff("attack_minimum_added_cold_damage", "ColdMin", ModType::Base),
        ModFlags::NONE,
        ATK,
    ),
    flagged(
        buff("attack_maximum_added_cold_damage", "ColdMax", ModType::Base),
        ModFlags::NONE,
        ATK,
    ),
    flagged(
        buff("spell_minimum_added_cold_damage", "ColdMin", ModType::Base),
        ModFlags::NONE,
        SPL,
    ),
    flagged(
        buff("spell_maximum_added_cold_damage", "ColdMax", ModType::Base),
        ModFlags::NONE,
        SPL,
    ),
];

/// Aura-like skills whose buffs apply to the player.
fn is_buff_skill(gem: &GemEffect<'_>) -> bool {
    let id = &gem.skill.id;
    !id.starts_with("Vaal")
        && !id.starts_with("Azmeri")
        && (gem.has_type("Aura") || gem.has_type("Herald") || gem.skill.name == "Tempest Shield")
}

fn skill_cfg(gem: &GemEffect<'_>) -> EvalConfig {
    let aura = if gem.has_type("Aura") {
        KeywordFlags::AURA
    } else {
        KeywordFlags::NONE
    };
    EvalConfig {
        keyword_flags: aura,
        skill_name: Some(gem.skill.name.clone()),
        skill_id: Some(gem.skill.id.clone()),
        skill_types: gem.type_ids(),
        ..EvalConfig::default()
    }
}

/// Effect multiplier of the buff (`inc` and `more` of aura effect modifiers).
fn buff_scale(skill_db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let inc = skill_db.sum(ModType::Inc, &AURA_EFFECT, cfg);
    ((1.0 + inc / 100.0) * skill_db.more(&AURA_EFFECT, cfg)).max(0.0)
}

fn buff_mods(
    gem: &GemEffect<'_>,
    stats: &std::collections::BTreeMap<String, f64>,
    scale: f64,
) -> Vec<Mod> {
    let source = format!("Skill:{}", gem.skill.name);
    let mut mods = Vec::new();
    for (stat, value) in stats.iter().filter(|(_, value)| **value != 0.0) {
        for entry in BUFF_STATS.iter().filter(|e| e.stat == stat) {
            let value = scale_value(*value, scale) / entry.div;
            mods.push(
                Mod::number(entry.name, entry.kind, value)
                    .with_flags(entry.flags)
                    .with_keyword_flags(entry.keywords)
                    .with_source(&source),
            );
        }
    }
    mods
}

/// Reservation of one pool in percent and flat units, before it is applied to the pool.
#[derive(Debug, Clone, Copy, Default)]
struct Reserved {
    flat: f64,
    percent: f64,
}

fn reserve_one(
    base: f64,
    scale: f64,
    skill_db: &dyn ModStore,
    cfg: &EvalConfig,
    pool: &str,
) -> f64 {
    let names = [format!("{pool}Reserved"), "Reserved".to_owned()];
    let reserved = [names[0].as_str(), names[1].as_str()];
    let eff_names = [
        format!("{pool}ReservationEfficiency"),
        "ReservationEfficiency".to_owned(),
    ];
    let eff = [eff_names[0].as_str(), eff_names[1].as_str()];
    let resource_more = skill_db.more(&reserved[..1], cfg);
    let generic_more = skill_db.more(&reserved[1..], cfg);
    let inc = skill_db.sum(ModType::Inc, &reserved, cfg);
    let efficiency = skill_db.sum(ModType::Inc, &eff, cfg).max(-100.0);
    let efficiency_more = skill_db.more(&eff, cfg);
    let start = (base * scale).trunc();
    if start == 0.0 {
        return 0.0;
    }
    let mut value = start + (start * inc / 100.0).trunc();
    value += (value * (resource_more - 1.0)).trunc();
    value += (value * (generic_more - 1.0)).trunc();
    round(value / (1.0 + efficiency / 100.0) / efficiency_more).max(0.0)
}

fn reservation(
    gem: &GemEffect<'_>,
    supports: &[&GemEffect<'_>],
    skill_db: &dyn ModStore,
    cfg: &EvalConfig,
) -> [Reserved; 2] {
    let Some(level) = gem.level_def() else {
        return [Reserved::default(); 2];
    };
    let multiplier = supports
        .iter()
        .filter_map(|s| s.level_def()?.mana_multiplier)
        .fold(1.0, |acc, m| acc * (1.0 + m / 100.0));
    let multiplier = (multiplier * 10_000.0).floor() / 10_000.0;
    let get = |key: &str| level.reservation.get(key).copied().unwrap_or(0.0);
    let blood_magic = skill_db.flag(&["BloodMagicReserved"], cfg);
    let mut mana = Reserved {
        flat: get("manaReservationFlat"),
        percent: get("manaReservationPercent"),
    };
    let mut life = Reserved {
        flat: get("lifeReservationFlat"),
        percent: get("lifeReservationPercent"),
    };
    if blood_magic {
        life.flat += mana.flat;
        life.percent += mana.percent;
        mana = Reserved::default();
    }
    let calc = |r: Reserved, pool: &str| Reserved {
        flat: reserve_one(r.flat, multiplier, skill_db, cfg, pool),
        percent: reserve_one(r.percent * 100.0, multiplier, skill_db, cfg, pool) / 100.0,
    };
    [calc(mana, "Mana"), calc(life, "Life")]
}

/// Support modifiers of the stat map that change the active skill (aura effect, reservation).
fn support_db<'a>(
    env: &'a Env<'_>,
    linked: &[&GemEffect<'_>],
    constants: Option<&GameConstantsBundle>,
) -> ModDB<'a> {
    let mut skill_db = ModDB::with_parent(&env.db);
    for (support, constants) in linked.iter().zip(std::iter::repeat(constants)) {
        let Some(constants) = constants else {
            break;
        };
        let stats = gems::level_stats(support, Some(constants));
        let source = format!("Support:{}", support.skill.name);
        for m in gems::stat_map_mods(&stats, constants, &source) {
            skill_db.add_mod(m);
        }
    }
    skill_db
}

/// Buff modifiers and reservation of one active skill.
fn skill_effects(
    env: &Env<'_>,
    active: &GemEffect<'_>,
    supports: &[GemEffect<'_>],
    constants: Option<&GameConstantsBundle>,
) -> (Vec<Mod>, [Reserved; 2]) {
    let linked: Vec<&GemEffect<'_>> = supports
        .iter()
        .filter(|s| gems::supports(s.skill, active.skill))
        .collect();
    let skill_db = support_db(env, &linked, constants);
    let cfg = skill_cfg(active);
    let mods = if is_buff_skill(active) {
        let stats = gems::level_stats(active, constants);
        buff_mods(active, &stats, buff_scale(&skill_db, &cfg))
    } else {
        Vec::new()
    };
    let reserved = if active.has_type("HasReservation") {
        reservation(active, &linked, &skill_db, &cfg)
    } else {
        [Reserved::default(); 2]
    };
    (mods, reserved)
}

/// Applies the buffs of enabled groups and sets the reservation outputs.
pub(in crate::calc) fn apply(
    env: &mut Env<'_>,
    groups: &[GemGroup<'_>],
    constants: Option<&GameConstantsBundle>,
    out: &mut Poe1CalcOutput,
) {
    let mut totals = [Reserved::default(); 2];
    let mut new_mods = Vec::new();
    for group in groups {
        for active in &group.actives {
            let (mods, reserved) = skill_effects(env, active, &group.supports, constants);
            new_mods.extend(mods);
            for (total, add) in totals.iter_mut().zip(reserved) {
                total.flat += add.flat;
                total.percent += add.percent;
            }
        }
    }
    for m in new_mods {
        env.db.add_mod(m);
    }
    output_reservation(env, totals, out);
}

fn output_reservation(env: &Env<'_>, totals: [Reserved; 2], out: &mut Poe1CalcOutput) {
    let cfg = EvalConfig::default();
    for (pool, total) in ["Mana", "Life"].into_iter().zip(totals) {
        let max = out.stat(pool);
        if max <= 0.0 {
            continue;
        }
        let extra = if pool == "Life" {
            env.db.sum(ModType::Base, &["ExtraLifeReserved"], &cfg)
        } else {
            0.0
        };
        let reserved = total.flat + (max * (total.percent + extra) / 100.0).ceil();
        out.set(&format!("{pool}Reserved"), reserved.min(max));
        out.set(
            &format!("{pool}ReservedPercent"),
            (reserved / max * 100.0).min(100.0),
        );
        out.set(&format!("{pool}Unreserved"), max - reserved);
        out.set(
            &format!("{pool}UnreservedPercent"),
            (max - reserved) / max * 100.0,
        );
    }
}
