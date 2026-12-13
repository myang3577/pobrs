//! Outputs of each weapon of an attack (upstream `output.MainHand` and `output.OffHand`). Each hit
//! pass has its own table, with the stats that upstream writes into the output of the pass.

pub(super) mod pass_speed;
mod pass_stats;

use super::super::skill::MainSkill;
use crate::calc::output::Poe1CalcOutput;
use pass_speed::BranchStats;
use pass_stats::STAT_RULES;

/// Stats of the damage that the other stages of an attack do not read, paired with their
/// precomputed `MainHand.` and `OffHand.` keys.
const DAMAGE_STATS: [(&str, [&str; 2]); 17] = [
    ("TotalMin", ["MainHand.TotalMin", "OffHand.TotalMin"]),
    ("TotalMax", ["MainHand.TotalMax", "OffHand.TotalMax"]),
    (
        "PhysicalMin",
        ["MainHand.PhysicalMin", "OffHand.PhysicalMin"],
    ),
    (
        "PhysicalMax",
        ["MainHand.PhysicalMax", "OffHand.PhysicalMax"],
    ),
    (
        "PhysicalEffMult",
        ["MainHand.PhysicalEffMult", "OffHand.PhysicalEffMult"],
    ),
    (
        "LightningMin",
        ["MainHand.LightningMin", "OffHand.LightningMin"],
    ),
    (
        "LightningMax",
        ["MainHand.LightningMax", "OffHand.LightningMax"],
    ),
    (
        "LightningEffMult",
        ["MainHand.LightningEffMult", "OffHand.LightningEffMult"],
    ),
    ("ColdMin", ["MainHand.ColdMin", "OffHand.ColdMin"]),
    ("ColdMax", ["MainHand.ColdMax", "OffHand.ColdMax"]),
    (
        "ColdEffMult",
        ["MainHand.ColdEffMult", "OffHand.ColdEffMult"],
    ),
    ("FireMin", ["MainHand.FireMin", "OffHand.FireMin"]),
    ("FireMax", ["MainHand.FireMax", "OffHand.FireMax"]),
    (
        "FireEffMult",
        ["MainHand.FireEffMult", "OffHand.FireEffMult"],
    ),
    ("ChaosMin", ["MainHand.ChaosMin", "OffHand.ChaosMin"]),
    ("ChaosMax", ["MainHand.ChaosMax", "OffHand.ChaosMax"]),
    (
        "ChaosEffMult",
        ["MainHand.ChaosEffMult", "OffHand.ChaosEffMult"],
    ),
];

/// Output name of the weapon of an attack with one weapon.
pub(in crate::calc::offence) fn single_weapon(skill: &MainSkill<'_>) -> &'static str {
    if skill.has_flag("shieldAttack") {
        "OffHand"
    } else {
        "MainHand"
    }
}

/// Records the stats of the hit pass `pass` in the table `name` of `out`.
pub(in crate::calc::offence) fn record(
    name: &str,
    pass: &Poe1CalcOutput,
    branch_stats: &BranchStats,
    out: &mut Poe1CalcOutput,
) {
    let hand = usize::from(name == "OffHand");
    let rules = &*STAT_RULES;
    for (stat, &value) in &pass.stats {
        if let Some(keys) = rules.get(stat.as_str()).and_then(|rule| rule.keys.as_ref()) {
            out.stats.insert(keys[hand].clone(), value);
        }
    }
    for (key, value) in branch_stats.entries(hand) {
        out.stats.insert(key.to_owned(), value);
    }
}

/// Moves the stats of the damage of an attack, which the other stages do not read, to the table of
/// its weapon. The ailment passes record the tables of both weapons of a dual wielded attack.
pub(in crate::calc::offence) fn record_hits(
    skill: &MainSkill<'_>,
    both_weapons: bool,
    out: &mut Poe1CalcOutput,
) {
    if !skill.is_attack() {
        return;
    }
    let hand = usize::from(single_weapon(skill) == "OffHand");
    for &(stat, keys) in &DAMAGE_STATS {
        if let Some(value) = out.stats.remove(stat)
            && !both_weapons
        {
            out.stats.insert(keys[hand].to_owned(), value);
        }
    }
}

/// Records the stats of the ailment pass of an attack with one weapon, then removes the stats
/// that an attack has for its weapons only from the stats of the attack. The weapons of a dual
/// wielded attack have them already.
pub(in crate::calc::offence) fn keep_for_weapons(
    skill: &MainSkill<'_>,
    single_pass: Option<&BranchStats>,
    out: &mut Poe1CalcOutput,
) {
    if !skill.is_attack() {
        return;
    }
    if let Some(branch_stats) = single_pass {
        let hand = usize::from(single_weapon(skill) == "OffHand");
        record_and_strip_single_hand(hand, branch_stats, out);
    } else {
        strip_weapon_stats(out);
    }
}

fn record_and_strip_single_hand(hand: usize, branch_stats: &BranchStats, out: &mut Poe1CalcOutput) {
    let rules = &*STAT_RULES;
    let mut recorded = Vec::with_capacity(96);
    out.stats.retain(|stat, &mut value| {
        // Prefixed keys (e.g. `MainHand.*`) are already in their final table.
        if stat.as_bytes().contains(&b'.') {
            return true;
        }
        let Some(rule) = rules.get(stat.as_str()) else {
            return true;
        };
        if let Some(keys) = &rule.keys {
            recorded.push((keys[hand].clone(), value));
        }
        !rule.weapon_only
    });
    recorded.extend(branch_stats.entries(hand).map(|(k, v)| (k.to_owned(), v)));
    out.stats.extend(recorded);
}

fn strip_weapon_stats(out: &mut Poe1CalcOutput) {
    let rules = &*STAT_RULES;
    out.stats.retain(|stat, _| {
        stat.as_bytes().contains(&b'.')
            || !rules
                .get(stat.as_str())
                .is_some_and(|rule| rule.weapon_only)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_weapon_has_the_stats_of_its_pass() {
        let mut pass = Poe1CalcOutput::default();
        pass.set("Speed", 2.0);
        pass.set("TotalMin", 10.0);
        pass.set("Repeats", 1.0);
        pass.set("LifeLeech", 3.0);
        pass.set("Life", 100.0);
        let mut branch_stats = BranchStats::default();
        branch_stats.set_cast_rate(2.5);
        let mut out = Poe1CalcOutput::default();
        record("OffHand", &pass, &branch_stats, &mut out);
        assert_eq!(out.stat("OffHand.Speed"), 2.0);
        assert_eq!(out.stat("OffHand.TotalMin"), 10.0);
        assert_eq!(out.stat("OffHand.CastRate"), 2.5);
        // Upstream sets `Repeats` of a pass only in the branch of its general speed.
        assert!(!out.stats.contains_key("OffHand.Repeats"));
        // The leech calculation records the leech of each pass.
        assert!(!out.stats.contains_key("OffHand.LifeLeech"));
        assert!(!out.stats.contains_key("OffHand.Life"));
    }
}
