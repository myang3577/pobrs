//! Leech of one hand pass (`CalcOffence.lua:482-660` and `:4604-4757`).

use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};

use super::super::super::{HandResult, is_fake_hit};
use super::super::stats::HitStatsInput;
use super::{ENERGY_SHIELD, LIFE, MANA, RESOURCES, modifier};
use crate::calc::breakdown::calcs::offense::leech::LeechTypeRow;
use crate::calc::damage::{TYPES, is_elemental};

/// Lowest leech speed multiplier. It keeps the duration finite.
const MIN_RATE_MOD: f64 = 0.01;

/// Leech percent of each damage type, per resource.
pub(super) type TypePercents = [[f64; 5]; 3];

/// Amount that one leech instance recovers, before the combined modifiers.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Amount {
    pub min: f64,
    pub max: f64,
    pub average: f64,
}

/// Leech of one resource in one hand pass.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct HandLeech {
    pub hit: Amount,
    pub crit: Amount,
    pub average: f64,
    pub instant_proportion: f64,
    pub duration: f64,
    pub instances: f64,
    pub active: ActiveLeech,
    /// Hits per second of the pass.
    pub hit_rate: f64,
}

/// Expected strongest leech instance of a hand. Only one instance per resource recovers at a time.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct ActiveLeech {
    pub amount: f64,
    pub instances: f64,
    pub crit_chance: f64,
    /// Instances of critical hits.
    pub crit_instances: f64,
    /// Expected roll amount of critical hits and of hits.
    pub amounts: (f64, f64),
    /// Expected roll of critical hits and of hits, between 0 and 1.
    pub factors: (f64, f64),
}

/// Expected highest of `instances` uniform rolls between `min` and `max` (`getEffectiveRoll`).
fn highest_roll(min: f64, max: f64, instances: f64) -> f64 {
    if max <= 0.0 || instances <= 0.0 {
        0.0
    } else if instances <= 1.0 {
        f64::midpoint(min, max)
    } else {
        min + instances / (instances + 1.0) * (max - min)
    }
}

/// Expected roll between 0 and 1 of the highest of `instances` rolls (`getEffectiveRoll`).
fn roll_factor(max: f64, instances: f64) -> f64 {
    if max <= 0.0 || instances <= 0.0 {
        0.0
    } else if instances <= 1.0 {
        0.5
    } else {
        instances / (instances + 1.0)
    }
}

/// Expected strongest of `instances` hits with a crit chance (`calcEffectiveInstanceRoll`).
pub(super) fn active_leech(
    hit: Amount,
    crit: Amount,
    crit_chance: f64,
    instances: f64,
) -> ActiveLeech {
    if instances <= 0.0 {
        return ActiveLeech::default();
    }
    let crits = if crit.max > 0.0 {
        instances * crit_chance
    } else {
        0.0
    };
    let hits = if hit.max > 0.0 {
        instances * (1.0 - crit_chance)
    } else {
        0.0
    };
    let total = crits + hits;
    if total <= 0.0 {
        return ActiveLeech::default();
    }
    let crit_active = 1.0 - (1.0 - crits / total).powf(total.max(1.0));
    let crit_amount = highest_roll(crit.min, crit.max, crits);
    let hit_amount = highest_roll(hit.min, hit.max, total);
    ActiveLeech {
        amount: crit_active * crit_amount + (1.0 - crit_active) * hit_amount,
        instances: total,
        crit_chance: crit_active,
        crit_instances: crits,
        amounts: (crit_amount, hit_amount),
        factors: (roll_factor(crit.max, crits), roll_factor(hit.max, total)),
    }
}

/// Whether the hits of the skill cannot leech the resource.
fn cannot_leech(inp: &HitStatsInput<'_>, cfg: &EvalConfig, resource: &str) -> bool {
    is_fake_hit(cfg)
        || inp.db.flag(&[&format!("CannotLeech{resource}")], cfg)
        || inp.env.enemy_db.flag(
            &[&format!("CannotLeech{resource}FromSelf")],
            &EvalConfig::default(),
        )
        || inp.db.flag(&[&format!("CannotGain{resource}")], cfg)
}

/// Leech percent of a damage type, including converted physical leech
/// (`getDmgTypeLeechPercent`).
fn type_percent(inp: &HitStatsInput<'_>, cfg: &EvalConfig, resource: &str, index: usize) -> f64 {
    let kind = TYPES[index];
    let blocked = inp.db.flag(
        &[&format!("Condition:No{resource}LeechFrom{kind}Damage")],
        cfg,
    ) || (is_elemental(index)
        && inp
            .db
            .flag(&[&format!("No{resource}LeechFromElementalDamage")], cfg));
    if blocked {
        return 0.0;
    }
    let generic = format!("Damage{resource}Leech");
    let typed = format!("{kind}Damage{resource}Leech");
    let elemental = format!("ElementalDamage{resource}Leech");
    let mut names = vec![generic.as_str(), typed.as_str()];
    if is_elemental(index) {
        names.push(elemental.as_str());
    }
    let convert_elem = is_elemental(index)
        && inp
            .db
            .flag(&[&format!("{resource}LeechBasedOnElementalDamage")], cfg);
    let convert_typed = index != 0
        && inp
            .db
            .flag(&[&format!("{resource}LeechBasedOn{kind}Damage")], cfg);
    let converted = if convert_elem || convert_typed {
        // Force `No{resource}LeechFromPhysicalDamage` to false when reading base physical leech.
        let mut temp_cfg = cfg.clone();
        temp_cfg
            .override_conditions
            .insert(format!("No{resource}LeechFromPhysicalDamage"), false);
        let phys_leech = format!("PhysicalDamage{resource}Leech");
        inp.db.sum(ModType::Base, &[&phys_leech], &temp_cfg)
    } else {
        0.0
    };
    inp.db.sum(ModType::Base, &names, cfg)
        + converted
        + inp
            .env
            .enemy_db
            .sum(ModType::Base, &[&format!("SelfDamage{resource}Leech")], cfg)
            / 100.0
}

/// Leech percents of the damage types that the hits of a pass can deal.
fn type_percents(inp: &HitStatsInput<'_>, hand: &HandResult, cfg: &EvalConfig) -> TypePercents {
    let mut percents = [[0.0; 5]; 3];
    let blocked = RESOURCES.map(|resource| cannot_leech(inp, cfg, resource));
    let totem = inp.setup.skill_flags.contains("totem");
    for index in (0..TYPES.len()).filter(|index| hand.hits.can_deal[*index]) {
        for (slot, resource) in RESOURCES.iter().enumerate() {
            if blocked[slot] {
                continue;
            }
            percents[slot][index] = match (totem, slot) {
                (true, LIFE) => inp.db.sum(ModType::Base, &["DamageLifeLeechToPlayer"], cfg),
                (true, _) => 0.0,
                (false, _) => type_percent(inp, cfg, resource, index),
            };
        }
    }
    if !blocked[LIFE] && inp.db.flag(&["GhostReaver"], &EvalConfig::default()) {
        for index in 0..TYPES.len() {
            percents[ENERGY_SHIELD][index] += percents[LIFE][index];
            percents[LIFE][index] = 0.0;
        }
    }
    percents
}

/// Damage of a type that leeches under the damage cap, and the share of the type in the hit, when
/// the type deals `value` and the other types deal their average (`total - average`).
fn leechable(total: f64, average: f64, value: f64, cap: f64) -> (f64, f64) {
    let all = total - average + value;
    if all > 0.0 {
        (all.min(cap) * value / all, value / all)
    } else {
        (0.0, 0.0)
    }
}

/// The leech of each damage type of a hit of a pass, for the breakdowns.
pub(super) fn type_rows(
    inp: &HitStatsInput<'_>,
    hand: &HandResult,
    crit: bool,
    slot: usize,
) -> [Option<LeechTypeRow>; 5] {
    let mut cfg = hand.cfg.clone();
    cfg.conditions.insert("CriticalStrike".to_owned(), crit);
    let percents = type_percents(inp, hand, &cfg);
    let hits = &hand.hits;
    let cap = inp.env.misc.leech_dmg_cap;
    let total = if crit {
        hits.crit_mitigated
    } else {
        hits.normal_mitigated
    };
    std::array::from_fn(|index| {
        let damage = if crit {
            hits.mitigated_crit(index)
        } else {
            hits.mitigated_hit(index)
        };
        let leeches = cfg.flags.contains(ModFlags::HIT) && hits.can_deal[index];
        (damage.max > 0.0).then(|| {
            let row = LeechTypeRow {
                damage: (damage.min, damage.max),
                ..LeechTypeRow::default()
            };
            if !leeches {
                return row;
            }
            let (min, share_min) = leechable(total, damage.average, damage.min, cap);
            let (max, share_max) = leechable(total, damage.average, damage.max, cap);
            LeechTypeRow {
                share: (share_min, share_max),
                leechable: (min, max),
                percent: percents[slot][index],
                ..row
            }
        })
    })
}

/// Leech amounts of one hit. The damage cap reduces all the damage types of the hit in
/// proportion. Upstream assumes that the other types roll their average.
fn pass_amounts(
    inp: &HitStatsInput<'_>,
    hand: &HandResult,
    percents: &TypePercents,
    crit: bool,
) -> [Amount; 3] {
    let cap = inp.env.misc.leech_dmg_cap;
    let hits = &hand.hits;
    let total = if crit {
        hits.crit_mitigated
    } else {
        hits.normal_mitigated
    };
    let mut amounts = [Amount::default(); 3];
    for index in 0..TYPES.len() {
        let damage = if crit {
            hits.mitigated_crit(index)
        } else {
            hits.mitigated_hit(index)
        };
        if damage.max <= 0.0 {
            continue;
        }
        let leechable = |value: f64| leechable(total, damage.average, value, cap).0;
        for (amount, percents) in amounts.iter_mut().zip(percents) {
            let share = percents[index].max(0.0) / 100.0;
            amount.min += leechable(damage.min) * share;
            amount.max += leechable(damage.max) * share;
            amount.average += leechable(damage.average) * share;
        }
    }
    amounts
}

/// Instant part of the leech of each resource.
fn instant_proportions(inp: &HitStatsInput<'_>, cfg: &EvalConfig) -> [f64; 3] {
    let mut proportions = RESOURCES.map(|resource| {
        inp.db
            .sum(ModType::Base, &[&format!("Instant{resource}Leech")], cfg)
            .clamp(0.0, 100.0)
            / 100.0
    });
    if inp.db.flag(&["ManaLeechRecoversEnergyShield"], cfg) {
        proportions[ENERGY_SHIELD] = (proportions[ENERGY_SHIELD] + proportions[MANA]).min(1.0);
    }
    proportions
}

/// Leech of one hand pass, with the leech percents of its non-critical hits.
pub(super) fn hand_leech(
    inp: &HitStatsInput<'_>,
    hand: &HandResult,
) -> ([HandLeech; 3], TypePercents) {
    let with_crit = |crit: bool| {
        let mut cfg = hand.cfg.clone();
        cfg.conditions.insert("CriticalStrike".to_owned(), crit);
        cfg
    };
    let cfg = with_crit(false);
    let percents = type_percents(inp, hand, &cfg);
    let (hit, crit) = if cfg.flags.contains(ModFlags::HIT) {
        let crit_percents = type_percents(inp, hand, &with_crit(true));
        (
            pass_amounts(inp, hand, &percents, false),
            pass_amounts(inp, hand, &crit_percents, true),
        )
    } else {
        ([Amount::default(); 3], [Amount::default(); 3])
    };
    let crit_chance = hand.crit_chance / 100.0;
    let hit_rate = hand.hit_chance / 100.0
        * inp.comb.hit_speed.unwrap_or(inp.comb.speed)
        * hand.dps_multiplier
        / inp.hand_divisor();
    let proportions = instant_proportions(inp, &cfg);
    let mut result = [HandLeech::default(); 3];
    for (slot, resource) in RESOURCES.iter().enumerate() {
        let leech = &mut result[slot];
        leech.hit = hit[slot];
        leech.crit = crit[slot];
        leech.average = crit_chance * crit[slot].average + (1.0 - crit_chance) * hit[slot].average;
        leech.instant_proportion = proportions[slot];
        leech.hit_rate = hit_rate;
        if leech.instant_proportion < 1.0 {
            let rate = modifier(inp, &format!("{resource}LeechRate"), &cfg).max(MIN_RATE_MOD);
            leech.duration = inp.env.misc.leech_base_duration / rate;
            leech.instances = if inp.show_average.hands {
                1.0
            } else {
                leech.duration * hit_rate
            };
            leech.active = active_leech(leech.hit, leech.crit, crit_chance, leech.instances);
        }
    }
    (result, percents)
}

#[cfg(test)]
mod tests {
    use super::{Amount, active_leech, highest_roll};

    const HIT: Amount = Amount {
        min: 10.0,
        max: 20.0,
        average: 15.0,
    };
    const NONE: Amount = Amount {
        min: 0.0,
        max: 0.0,
        average: 0.0,
    };

    #[test]
    fn highest_roll_rises_with_overlapping_instances() {
        assert!((highest_roll(10.0, 20.0, 0.5) - 15.0).abs() < 1e-9);
        assert!((highest_roll(10.0, 20.0, 1.0) - 15.0).abs() < 1e-9);
        assert!((highest_roll(10.0, 20.0, 4.0) - 18.0).abs() < 1e-9);
        assert!(highest_roll(10.0, 20.0, 0.0).abs() < 1e-9);
    }

    #[test]
    fn crits_dominate_overlapping_instances() {
        let crit = Amount {
            min: 40.0,
            max: 40.0,
            average: 40.0,
        };
        let active = active_leech(HIT, crit, 0.25, 4.0);
        let chance = 1.0 - 0.75f64.powi(4);
        assert!((active.crit_chance - chance).abs() < 1e-9);
        assert!((active.amount - (chance * 40.0 + (1.0 - chance) * 18.0)).abs() < 1e-9);
        assert!((active.instances - 4.0).abs() < 1e-9);
    }

    #[test]
    fn instances_without_leech_are_not_active() {
        let active = active_leech(NONE, NONE, 0.5, 4.0);
        assert!(active.amount.abs() < 1e-9 && active.instances.abs() < 1e-9);
        let crit_only = active_leech(NONE, HIT, 0.5, 4.0);
        assert!((crit_only.instances - 2.0).abs() < 1e-9);
        assert!((crit_only.crit_chance - 1.0).abs() < 1e-9);
    }
}
