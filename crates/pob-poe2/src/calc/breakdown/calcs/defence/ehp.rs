//! Chance to be hit and damaged, number of hits, and effective hit pool
//! (`CalcDefence.lua:3311-3405`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, f, ne};

/// `a hit` or `an hit` of the configured damage category, as upstream writes it.
fn article(category: &str) -> String {
    let article = if matches!(category, "Average" | "Untyped") {
        "n "
    } else {
        " "
    };
    format!("a{article}{category}")
}

/// Values of the chance to take damage from a hit.
pub(in crate::calc) struct DamageChance<'a> {
    pub category: &'a str,
    /// Block chance, from 0 to 1.
    pub block: f64,
    /// Block effect in percent, when it is not 100.
    pub block_effect: Option<f64>,
    pub suppression: f64,
    pub deflection: f64,
    /// Average chance to avoid the damage of each type.
    pub avoid: f64,
    pub total: f64,
}

/// `breakdown.ConfiguredDamageChance` (`CalcDefence.lua:3311-3329`).
pub(in crate::calc) fn damage_chance(b: &mut Breakdowns, chance: &DamageChance<'_>) {
    let mut lines = vec![format!(
        "{} ^8(chance for block to fail)",
        f(1.0 - chance.block, 2)
    )];
    if let Some(effect) = chance.block_effect {
        lines.push(format!("x {} ^8(block effect)", f(effect / 100.0, 2)));
    }
    if ne(chance.suppression, 1.0) {
        lines.push(format!(
            "x {} ^8(suppression effect)",
            f(chance.suppression, 3)
        ));
    }
    if ne(chance.deflection, 1.0) {
        lines.push(format!("x {} ^8(deflect effect)", f(chance.deflection, 3)));
    }
    if chance.avoid > 0.0 {
        lines.push(format!(
            "x {} ^8(chance for avoidance to fail)",
            f(1.0 - chance.avoid / 100.0, 2)
        ));
    }
    lines.push(format!(
        "= {}% ^8(of damage taken from {} hit)",
        f(chance.total, 1),
        article(chance.category)
    ));
    b.set("ConfiguredDamageChance", lines);
}

/// Avoidance values of the chance to be hit.
pub(in crate::calc) struct HitAvoidance<'a> {
    pub category: &'a str,
    /// Evade chance of each hit type: melee, projectile, spell, and spell projectile.
    pub evade: [f64; 4],
    /// Not hit chance of spells and spell projectiles.
    pub spell_misses: [f64; 2],
    pub attack_dodge: f64,
    pub spell_dodge: f64,
    /// Chance to avoid projectiles, when the avoidance does not depend on the damage type.
    pub avoid_projectiles: f64,
    pub avoid_all: f64,
    pub worst_of: f64,
    /// Chance not to be hit.
    pub total: f64,
}

fn fail_line(lines: &mut Vec<String>, prefix: &str, chance: f64, what: &str) {
    lines.push(format!(
        "{prefix}{} ^8(chance for {what} to fail)",
        f(1.0 - chance / 100.0, 2)
    ));
}

/// The lines of the evasion, dodge, and avoidance of the configured category.
fn category_lines(lines: &mut Vec<String>, hit: &HitAvoidance<'_>) {
    let [melee, projectile, spell, spell_projectile] = hit.evade;
    let (evade, dodge, projectiles) = match hit.category {
        "Melee" => (melee, hit.attack_dodge, false),
        "Projectile" => (projectile, hit.attack_dodge, true),
        "Spell" => (spell, hit.spell_dodge, false),
        "SpellProjectile" => (spell_projectile, hit.spell_dodge, true),
        "Average" => {
            average_lines(lines, hit);
            return;
        }
        _ => return,
    };
    if evade > 0.0 {
        fail_line(lines, "", evade, "evasion");
    }
    if dodge > 0.0 {
        // Upstream writes no `x` before the dodge of spells.
        let prefix = if hit.category.starts_with("Spell") {
            ""
        } else {
            "x "
        };
        fail_line(lines, prefix, dodge, "dodge");
    }
    if projectiles && hit.avoid_projectiles > 0.0 {
        fail_line(lines, "x ", hit.avoid_projectiles, "avoidance");
    }
}

/// The lines of the average of all hit types.
fn average_lines(lines: &mut Vec<String>, hit: &HitAvoidance<'_>) {
    let [melee, projectile, ..] = hit.evade;
    let [spell, spell_projectile] = hit.spell_misses;
    if melee > 0.0 || projectile > 0.0 || spell > 0.0 || spell_projectile > 0.0 {
        let average = (melee + projectile + spell + spell_projectile) / 4.0;
        fail_line(lines, "", average, "evasion");
    }
    if hit.attack_dodge > 0.0 || hit.spell_dodge > 0.0 {
        let average = f64::midpoint(hit.attack_dodge, hit.spell_dodge);
        fail_line(lines, "x", average, "dodge");
    }
    if hit.avoid_projectiles > 0.0 {
        fail_line(lines, "x ", hit.avoid_projectiles / 2.0, "avoidance");
    }
}

/// `breakdown.ConfiguredNotHitChance` (`CalcDefence.lua:3334-3374`).
pub(in crate::calc) fn not_hit(b: &mut Breakdowns, hit: &HitAvoidance<'_>) {
    let mut lines = Vec::new();
    category_lines(&mut lines, hit);
    if hit.avoid_all > 0.0 {
        fail_line(&mut lines, "x ", hit.avoid_all, "damage avoidance");
    }
    if hit.worst_of > 1.0 {
        lines.push(format!("unlucky worst of {}", d(hit.worst_of)));
    }
    lines.push(format!(
        "= {}% ^8(chance to be hit by {} hit)",
        d(100.0 - hit.total),
        article(hit.category)
    ));
    b.set("ConfiguredNotHitChance", lines);
}

/// `breakdown.TotalNumberOfHits`, `breakdown.TotalEHP`, and `breakdown.EHPSurvivalTime`
/// (`CalcDefence.lua:3375-3402`). `hits` holds the mitigated hits, the chance to be hit from 0 to
/// 1, and the total hits; `damage` the incoming damage and the effective hit pool; `time` the time
/// of an enemy skill and the survival time.
pub(in crate::calc) fn hits(
    b: &mut Breakdowns,
    (mitigated, hit_chance, total): (f64, f64, f64),
    (damage, ehp): (f64, f64),
    (skill_time, survival): (f64, f64),
) {
    let total_line = format!(
        "{} ^8(total average number of hits you can take)",
        f(total, 2)
    );
    b.set(
        "TotalNumberOfHits",
        vec![
            format!("{} ^8(Number of mitigated hits)", f(mitigated, 2)),
            format!("/ {} ^8(Chance to even be hit)", f(hit_chance, 2)),
            format!("= {total_line}"),
        ],
    );
    b.set(
        "TotalEHP",
        vec![
            total_line.clone(),
            format!("x {} ^8(total incoming damage)", d(damage)),
            format!("= {} ^8(total damage you can take)", d(ehp)),
        ],
    );
    b.set(
        "EHPSurvivalTime",
        vec![
            total_line,
            format!("x {} ^8enemy attack/cast time", f(skill_time, 2)),
            format!(
                "= {} seconds ^8(total time it would take to die)",
                f(survival, 2)
            ),
        ],
    );
}
