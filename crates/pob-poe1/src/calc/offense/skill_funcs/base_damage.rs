//! Skills whose base damage comes from life, mana, or energy shield.

use super::super::skill_misc::enabled_skills;
use super::super::timing::totems;
use super::super::timing::triggers::sources::{is_same_skill, slots_match};
use super::SkillFunc;
use crate::calc::modlib::{round, skill_data_flag, skill_data_text};
use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModType};

/// Share of life in percent that Blood Sacrament reserves for each stage without a reservation.
const DEFAULT_LIFE_PERCENT: f64 = 3.0;

/// Casts that Dark Pact of Ruin needs for one Ruin stack of damage.
const CASTS_TO_RUIN: f64 = 7.0;

/// Sets the base damage. Returns false for a skill without such a rule.
pub(super) fn apply(func: &mut SkillFunc<'_, '_>) -> bool {
    let id = func.id().to_owned();
    match id.as_str() {
        "HeraldOfAsh" => {
            let dot = func.data("hoaOverkill")
                * (1.0 + func.data("hoaMoreBurn") / 100.0)
                * func.data("hoaOverkillPercent");
            func.set("FireDot", dot);
        }
        "MoltenShell" | "VaalMoltenShell" => {
            let mitigated = func.data(&format!("{id}DamageMitigated"));
            let reflected = mitigated * func.data("moltenShellReflect") / 100.0;
            set_range(func, "Fire", "", reflected);
        }
        "RighteousFire" | "RighteousFireAltX" | "VaalRighteousFire" => righteous_fire(func, &id),
        "Bodyswap" | "BodyswapAltX" if func.part() == 1 => explode(func, func.pool("Life")),
        "DeathWish" if func.part() == 2 => explode(func, func.player_pool("Life")),
        "DarkPact" => dark_pact(func),
        "DarkPactAltX" => dark_pact_of_ruin(func),
        "ForbiddenRite" | "ForbiddenRiteAltX" => forbidden_rite(func, id == "ForbiddenRite"),
        "Manabond" => manabond(func),
        "AvengingFlame" => avenging_flame(func),
        _ => return false,
    }
    true
}

/// The totem with the most life in the socket group triggers the skill, and deals a part of its
/// life.
fn avenging_flame(func: &mut SkillFunc<'_, '_>) {
    let env = func.env;
    let life = enabled_skills(env)
        .map(|(skill, _)| skill)
        .filter(|skill| {
            skill.has_flag("totem")
                && !is_same_skill(skill, func.skill)
                && slots_match(skill, func.skill)
        })
        .map(|skill| totems::life(env, &skill, &skill.mod_db(env), &skill.config()))
        .fold(0.0, f64::max);
    add_range(func, "Fire", life * func.data("lifeDealtAsFire") / 100.0);
}

/// Adds chaos damage for the life that a Sacrifice support consumes.
pub(super) fn sacrifice_life(func: &mut SkillFunc<'_, '_>) {
    let Some(percent) = func.data_opt("sacrificeLifePercent") else {
        return;
    };
    let life = if func.skill.has_flag("totem") {
        func.pool("Life")
    } else {
        func.player_pool("LifeUnreserved")
    };
    let added = (life * percent / 100.0 * func.data("sacrificeLifeAsChaos") / 100.0).floor();
    for bound in ["ChaosMin", "ChaosMax"] {
        func.add(bound, ModType::Base, added);
    }
}

/// Sacrificial Zeal adds a quarter of the mana cost as physical damage of spells.
pub(super) fn sacrificial_zeal(func: &mut SkillFunc<'_, '_>) {
    if !func.flag("Condition:SacrificialZeal") {
        return;
    }
    let added = (func.out.stat("ManaCost") / 4.0).floor();
    for bound in ["PhysicalMin", "PhysicalMax"] {
        func.db.add_mod(
            Mod::number(bound, ModType::Base, added)
                .with_flags(ModFlags::SPELL)
                .with_source("Sacrificial Zeal"),
        );
    }
}

/// Adds a part of the life of a corpse to the base damage of a skill that explodes it.
pub(super) fn explode_corpse(func: &mut SkillFunc<'_, '_>) {
    if !skill_data_flag(func.db, func.cfg, "explodeCorpse") {
        return;
    }
    let life = super::explosion::monster_life(func.env, func.db, func.cfg);
    let multiplier = func
        .data_opt("corpseExplosionLifeMultiplier")
        .unwrap_or_else(|| func.data("selfFireExplosionLifeMultiplier"));
    let kind = skill_data_text(func.db, func.cfg, "corpseExplosionDamageType")
        .unwrap_or_else(|| "Fire".to_owned());
    set_range(func, &kind, "Bonus", life * multiplier);
}

/// Sets the minimum and maximum base damage of one type.
fn set_range(func: &mut SkillFunc<'_, '_>, kind: &str, part: &str, value: f64) {
    for bound in ["Min", "Max"] {
        func.set(&format!("{kind}{part}{bound}"), value);
    }
}

fn add_range(func: &mut SkillFunc<'_, '_>, kind: &str, value: f64) {
    for bound in ["Min", "Max"] {
        let key = format!("{kind}{bound}");
        let base = func.data(&key);
        func.set(&key, base + value);
    }
}

fn explode(func: &mut SkillFunc<'_, '_>, life: f64) {
    let damage = life * func.data("selfFireExplosionLifeMultiplier");
    set_range(func, "Fire", "Bonus", damage);
}

fn righteous_fire(func: &mut SkillFunc<'_, '_>, id: &str) {
    let totem = func.skill.has_flag("totem");
    let alive = func.player_pool("LifeUnreserved") > 1.0;
    let dot = match id {
        "VaalRighteousFire" => {
            let pool = if totem {
                func.pool("Life")
            } else {
                func.player_pool("Life") + func.player_pool("EnergyShield")
            };
            pool * func.data("percentSacrificed") * func.data("RFMultiplier")
        }
        "RighteousFireAltX" if alive => func.player_pool("Mana") * func.data("RFManaMultiplier"),
        "RighteousFire" if totem || alive => {
            func.pool("Life") * func.data("RFLifeMultiplier")
                + func.pool("EnergyShield") * func.data("RFESMultiplier")
        }
        _ => return,
    };
    func.set("FireDot", dot);
}

fn dark_pact(func: &mut SkillFunc<'_, '_>) {
    let life = if func.part() == 1 {
        func.pool("Life")
    } else {
        func.data("skeletonLife")
    };
    let added = life * func.data("lifeDealtAsChaos") / 100.0;
    add_range(func, "Chaos", added);
}

fn dark_pact_of_ruin(func: &mut SkillFunc<'_, '_>) {
    let sacrificed = func.pool("Life") * func.data("percentageLifeSacrificed") / 100.0;
    let added = sacrificed * func.data("percentageSacrificedDealtAsChaos") / 100.0;
    let casts = if func.part() == 2 {
        1.0
    } else {
        CASTS_TO_RUIN / (1.0 + func.data("additionalRuinChance").min(100.0) / 100.0)
    };
    add_range(func, "Chaos", (added / casts).floor());
}

/// Forbidden Rite deals a part of life and energy shield as chaos damage, also to the player.
fn forbidden_rite(func: &mut SkillFunc<'_, '_>, with_life: bool) {
    const TAKEN: [&str; 4] = [
        "DamageTaken",
        "ChaosDamageTaken",
        "DamageTakenWhenHit",
        "ChaosDamageTakenWhenHit",
    ];
    let global = EvalConfig::default();
    let taken = ((1.0 + func.db.sum(ModType::Inc, &TAKEN, &global) / 100.0)
        * func.db.more(&TAKEN, &global))
    .max(0.0);
    let flat = round(func.db.sum(ModType::Base, &TAKEN, &global) * taken).floor();
    let resistance = if func.skill.has_flag("totem") {
        func.out.stat("TotemChaosResist")
    } else {
        func.player_pool("ChaosResist")
    };
    let mut damage = 0.0;
    let mut self_damage = flat;
    for (pool, dealt, received) in [
        ("Life", "lifeDealtAsChaos", "SelfDamageTakenLife"),
        (
            "EnergyShield",
            "energyShieldDealtAsChaos",
            "SelfDamageTakenES",
        ),
    ] {
        if pool == "Life" && !with_life {
            continue;
        }
        let amount = func.pool(pool);
        damage += amount * func.data(dealt);
        let hit = round(amount * func.data(received));
        self_damage += (hit * (100.0 - resistance) / 100.0 * taken).floor();
    }
    add_range(func, "Chaos", damage);
    if func.part() == 2 {
        func.scale_dps(func.out.stat("ProjectileCount") + 1.0);
    }
    func.out.set("FRDamageTaken", self_damage);
}

fn manabond(func: &mut SkillFunc<'_, '_>) {
    let missing = func
        .data_opt("ManabondMissingUnreservedManaPercentage")
        .map_or(100.0, |missing| missing.clamp(0.0, 100.0));
    let gained = func.data("ManabondMissingManaGainPercent") / 100.0;
    let added = (gained * missing / 100.0 * func.player_pool("ManaUnreserved")).floor();
    for bound in ["LightningMin", "LightningMax"] {
        func.add(bound, ModType::Base, added);
    }
}

/// Blood Sacrament gets the life that it reserves for each stage as multipliers of its radius
/// and damage (`initialFunc`).
pub(super) fn blood_sacrament(func: &mut SkillFunc<'_, '_>) {
    let stats = &func.env.db.state.stats;
    let stat = |name: &str| stats.get(name).copied().unwrap_or(0.0);
    let life = stat("Life");
    if life > 0.0 && stat("LifeReserved") >= life {
        return;
    }
    let reserved = func
        .env
        .skill_reservations
        .get(&func.skill.skill.name)
        .map(|reservation| reservation.reserved[1]);
    let percent = reserved.map_or(0.0, |reserved| reserved.percent);
    let base = reserved
        .filter(|reserved| reserved.flat != 0.0 || reserved.percent != 0.0)
        .map_or(f64::INFINITY, |reserved| {
            reserved.flat + (life * reserved.percent / 100.0).ceil()
        });
    let per_stage = if percent == 0.0 {
        DEFAULT_LIFE_PERCENT
    } else {
        percent
    };
    let source = "Blood Sacrament";
    for (name, value) in [
        (
            "Multiplier:ChannelledLifeReservedPercentPerStage",
            per_stage,
        ),
        ("Multiplier:ChannelledLifeReservedPerStage", base),
    ] {
        func.db
            .add_mod(Mod::number(name, ModType::Base, value).with_source(source));
    }
}
