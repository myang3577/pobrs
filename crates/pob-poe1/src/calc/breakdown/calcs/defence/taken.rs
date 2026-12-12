//! Damage from the enemy and its multipliers (`CalcDefence.lua` `calcs.buildDefenceEstimations`).

use pob_core::breakdown::lua_format::{d, f, ne};
use pob_core::breakdown::{BreakdownTable, Breakdowns, CalcBreakdown, MultiChain};

const DAMAGE_TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

/// A breakdown of one table.
fn table(label: &str, columns: &[&str], rows: Vec<Vec<String>>) -> CalcBreakdown {
    let mut table = BreakdownTable::new(columns);
    table.label = Some(label.to_owned());
    table.rows = rows;
    CalcBreakdown {
        lines: Vec::new(),
        tables: vec![table],
        radius: None,
    }
}

/// The hit damage of one type of the enemy.
#[derive(Default)]
pub(in crate::calc) struct EnemyDamage {
    /// Whether the configuration sets the damage.
    pub configured: bool,
    /// Damage before the modifiers.
    pub raw: f64,
    pub mult: f64,
    pub crit_effect: f64,
    pub total: f64,
}

/// `breakdown[damageType.."EnemyDamage"]` and `breakdown.totalEnemyDamage`
/// (`CalcDefence.lua:1748-1873`), in the order of the damage types.
pub(in crate::calc) fn enemy_damage(b: &mut Breakdowns, damages: &[EnemyDamage; 5]) {
    let mut rows = Vec::new();
    for (kind, damage) in DAMAGE_TYPES.into_iter().zip(damages) {
        let source = if damage.configured {
            "Config"
        } else {
            "Default"
        };
        let extra = damage.total - damage.raw * damage.mult * damage.crit_effect;
        let mut lines = vec![
            format!("from {source}: {}", d(damage.raw)),
            format!("* {} (modifiers to enemy damage)", f(damage.mult, 2)),
            format!("* {} (enemy crit effect)", f(damage.crit_effect, 3)),
        ];
        if extra != 0.0 {
            let sign = if extra > 0.0 { "+" } else { "-" };
            lines.push(format!(
                "{sign} {} (enemy damage conversion)",
                d(extra.abs())
            ));
        }
        lines.push(format!("= {}", d(damage.total)));
        b.set(format!("{kind}EnemyDamage"), lines);
        let sign = if extra > 0.0 {
            "+"
        } else if extra < 0.0 {
            "-"
        } else {
            ""
        };
        rows.push(vec![
            kind.to_owned(),
            d(damage.raw),
            f(damage.mult, 2),
            f(damage.crit_effect, 2),
            format!("{sign}{}", d(extra.abs())),
            d(damage.total),
            source.to_owned(),
        ]);
    }
    let columns = [
        "Type",
        "Value",
        "Mult",
        "Crit",
        "Conversion",
        "Final",
        "From",
    ];
    b.set_breakdown(
        "totalEnemyDamage",
        table("Total damage from the enemy", &columns, rows),
    );
}

/// `breakdown[damageType.."TakenDamage"]` and `breakdown.totalTakenDamage`
/// (`CalcDefence.lua:1902-1950`): the damage of the enemy, the shares that each type is taken
/// as, and the damage taken of each type.
pub(in crate::calc) fn taken_damage(
    b: &mut Breakdowns,
    enemy: &[f64; 5],
    shift: &[[f64; 5]; 5],
    taken: &[f64; 5],
) {
    let columns = ["Type", "Value"];
    for (to, kind) in DAMAGE_TYPES.into_iter().enumerate() {
        let mut rows = vec![vec![kind.to_owned(), d(enemy[to] * shift[to][to] / 100.0)]];
        for (from, from_kind) in DAMAGE_TYPES.into_iter().enumerate() {
            let damage = enemy[from] * shift[from][to] / 100.0;
            if from != to && damage > 0.0 {
                rows.push(vec![from_kind.to_owned(), d(damage)]);
            }
        }
        b.set_breakdown(format!("{kind}TakenDamage"), table("Taken", &columns, rows));
    }
    let rows = DAMAGE_TYPES
        .into_iter()
        .zip(taken)
        .map(|(kind, value)| vec![kind.to_owned(), d(*value)])
        .collect();
    b.set_breakdown(
        "totalTakenDamage",
        table(
            "Total damage taken from the enemy after taken as",
            &columns,
            rows,
        ),
    );
}

/// `breakdown[damageType.."TakenDotMult"]` (`CalcDefence.lua:2018-2028`): the resistance, the
/// damage reduction, the increased and more damage taken, and the multiplier.
pub(in crate::calc) fn taken_dot_mult(
    b: &mut Breakdowns,
    kind: &str,
    (resist, reduction): (f64, f64),
    (inc, more, total): (f64, f64, f64),
) {
    let mut lines = Vec::new();
    MultiChain::new(None)
        .label("DoT Multiplier:")
        .factor(
            format!("{} ^8(resistance)", f(1.0 - resist / 100.0, 2)),
            1.0 - resist / 100.0,
        )
        .factor(
            format!(
                "{} ^8({} damage reduction)",
                f(1.0 - reduction / 100.0, 2),
                kind.to_lowercase()
            ),
            1.0 - reduction / 100.0,
        )
        .factor(
            format!(
                "{} ^8(increased/reduced damage taken)",
                f(1.0 + inc / 100.0, 2)
            ),
            1.0 + inc / 100.0,
        )
        .factor(format!("{} ^8(more/less damage taken)", f(more, 2)), more)
        .total(format!("= {}", f(total, 2)))
        .write(&mut lines);
    b.set(format!("{kind}TakenDotMult"), lines);
}

/// How hits of one type are mitigated.
pub(in crate::calc) struct HitMitigation {
    pub resist: f64,
    pub enemy_pen: f64,
    pub res_mult: f64,
    /// Damage reduction that is not from armour.
    pub reduction: f64,
    pub overwhelm: f64,
    /// Damage of the hit before mitigation.
    pub damage: f64,
    pub armour_reduct: f64,
    /// Percentage of armour that applies, or `None` when ward replaces armour.
    pub armour_applies: Option<f64>,
    pub reduct_mult: f64,
    pub taken_flat: f64,
    pub taken_mult: f64,
    pub suppress_mult: f64,
    pub impale: f64,
    /// `<Type>TakenHitMult`.
    pub total: f64,
}

impl HitMitigation {
    /// The lines about the hit and armour.
    fn armour_lines(&self, lines: &mut Vec<String>) {
        if ne(self.res_mult, 1.0) {
            lines.push(format!(
                "Enemy Hit Damage After Resistance: {} ^8(total incoming damage)",
                d(self.damage * self.res_mult)
            ));
        } else {
            lines.push(format!(
                "Enemy Hit Damage: {} ^8(total incoming damage)",
                d(self.damage)
            ));
        }
        if let Some(percent) = self.armour_applies.filter(|percent| ne(*percent, 100.0)) {
            lines.push(format!("{}% percent of armour applies", d(percent)));
        }
    }
}

/// `breakdown[damageType.."DamageReduction"]` (`CalcDefence.lua:2073-2095`).
pub(in crate::calc) fn damage_reduction(b: &mut Breakdowns, kind: &str, hit: &HitMitigation) {
    let mut lines = Vec::new();
    if hit.armour_reduct != 0.0 {
        hit.armour_lines(&mut lines);
        lines.push(format!("Reduction from Armour: {}%", d(hit.armour_reduct)));
    }
    if hit.reduction != 0.0 {
        lines.push(format!(
            "Base {kind} Damage Reduction: {}%",
            d(hit.reduction)
        ));
    }
    if hit.overwhelm != 0.0 {
        lines.push(format!(
            "Enemy Overwhelm {kind} Damage: {}%",
            d(hit.overwhelm)
        ));
    }
    let parts = [hit.armour_reduct, hit.reduction, hit.overwhelm]
        .into_iter()
        .filter(|part| *part != 0.0)
        .count();
    if parts >= 2 {
        lines.push(format!(
            "Total {kind} Damage Reduction: {}%",
            d(100.0 - hit.reduct_mult * 100.0)
        ));
    }
    b.set(format!("{kind}DamageReduction"), lines);
}

/// `breakdown[damageType.."TakenHitMult"]` (`CalcDefence.lua:2121-2170`).
pub(in crate::calc) fn taken_hit_mult(b: &mut Breakdowns, kind: &str, hit: &HitMitigation) {
    let mut lines = Vec::new();
    if hit.resist != 0.0 {
        lines.push(format!("Resistance: {}", f(1.0 - hit.resist / 100.0, 2)));
    }
    if hit.enemy_pen != 0.0 {
        lines.push(format!("+ Enemy Pen: {}", f(hit.enemy_pen / 100.0, 2)));
    }
    if hit.resist != 0.0 && hit.enemy_pen != 0.0 {
        lines.push(format!("= {}", f(hit.res_mult, 2)));
    }
    if hit.reduction != 0.0 {
        lines.push(format!(
            "Base {kind} Damage Taken: {}",
            f(1.0 - hit.reduction / 100.0, 2)
        ));
    }
    if hit.armour_reduct != 0.0 {
        hit.armour_lines(&mut lines);
        lines.push(format!(
            "Reduction from Armour: {}",
            f(1.0 - hit.armour_reduct / 100.0, 2)
        ));
    }
    if hit.overwhelm != 0.0 {
        lines.push(format!(
            "+ Enemy Overwhelm {kind} Damage: {}",
            f(hit.overwhelm / 100.0, 2)
        ));
    }
    if hit.reduction != 0.0 || hit.armour_reduct != 0.0 || hit.overwhelm != 0.0 {
        lines.push(format!("= {}", f(hit.reduct_mult, 2)));
    }
    let base_mult = hit.res_mult * hit.reduct_mult;
    if ne(hit.res_mult, 1.0) && ne(hit.reduct_mult, 1.0) {
        lines.push(format!(
            "{} x {} = {}",
            f(hit.res_mult, 2),
            f(hit.reduct_mult, 2),
            f(base_mult, 3)
        ));
    }
    after_reduction(&mut lines, hit);
    b.set(format!("{kind}TakenHitMult"), lines);
}

/// The lines of the flat damage taken and the multipliers after damage reduction.
fn after_reduction(lines: &mut Vec<String>, hit: &HitMitigation) {
    if hit.taken_flat != 0.0 {
        lines.push(format!("+ Flat: {}", d(hit.taken_flat)));
    }
    if ne(hit.taken_mult, 1.0) {
        lines.push(format!("x Taken: {}", f(hit.taken_mult, 3)));
    }
    if ne(hit.suppress_mult, 1.0) {
        lines.push(format!("x Spell Suppression: {}", f(hit.suppress_mult, 3)));
    }
    if hit.impale != 0.0 {
        lines.push(format!("+ Impale: {}", f(hit.impale, 1)));
    }
    if ne(hit.taken_mult, 1.0)
        || hit.taken_flat != 0.0
        || ne(hit.suppress_mult, 1.0)
        || hit.impale != 0.0
    {
        lines.push(format!("= {}", f(hit.total, 3)));
    }
}
