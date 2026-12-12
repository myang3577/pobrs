//! Enemy damage and the damage taken from it (`CalcDefence.lua:2236-2490`).

use pob_core::breakdown::lua_format::{d, f};
use pob_core::breakdown::{BreakdownTable, Breakdowns, MultiChain};

/// The enemy damage of one type.
pub(in crate::calc) struct EnemyDamage<'a> {
    pub damage_type: &'a str,
    /// Whether the damage is the default of the type, not a config value.
    pub default: bool,
    pub base: f64,
    pub mult: f64,
    pub crit_effect: f64,
    /// Damage that conversion and gain add, or that conversion removes.
    pub conversion: f64,
    pub total: f64,
}

/// `breakdown.totalEnemyDamage`, empty before the rows of each type.
pub(in crate::calc) fn total_enemy_damage(b: &mut Breakdowns) {
    let mut table = BreakdownTable::new(&[
        "Type",
        "Value",
        "Mult",
        "Crit",
        "Conversion",
        "Final",
        "From",
    ]);
    table.label = Some("Total damage from the enemy".to_owned());
    b.entry("totalEnemyDamage").tables = vec![table];
}

/// `breakdown[damageType.."EnemyDamage"]` and its row of `breakdown.totalEnemyDamage`
/// (`CalcDefence.lua:2333-2353`).
pub(in crate::calc) fn enemy_damage(b: &mut Breakdowns, damage: &EnemyDamage<'_>) {
    let from = if damage.default { "Default" } else { "Config" };
    let mut lines = vec![
        format!("from {from}: {}", d(damage.base)),
        format!("* {} (modifiers to enemy damage)", f(damage.mult, 2)),
        format!("* {} (enemy crit effect)", f(damage.crit_effect, 3)),
    ];
    let conversion = damage.conversion;
    if conversion != 0.0 {
        let sign = if conversion > 0.0 { "+" } else { "-" };
        lines.push(format!(
            "{sign} {} (enemy damage conversion)",
            d(conversion.abs())
        ));
    }
    lines.push(format!("= {}", d(damage.total)));
    b.set(format!("{}EnemyDamage", damage.damage_type), lines);
    let sign = if conversion > 0.0 {
        "+"
    } else if conversion < 0.0 {
        "-"
    } else {
        ""
    };
    let row = vec![
        damage.damage_type.to_owned(),
        d(damage.base),
        f(damage.mult, 2),
        f(damage.crit_effect, 2),
        format!("{sign}{}", d(conversion.abs())),
        d(damage.total),
        from.to_owned(),
    ];
    push_row(b, "totalEnemyDamage", row);
}

fn push_row(b: &mut Breakdowns, name: &str, row: Vec<String>) {
    if let Some(table) = b.entry(name).tables.first_mut() {
        table.rows.push(row);
    }
}

fn type_value_table(label: &str, rows: Vec<Vec<String>>) -> BreakdownTable {
    let mut table = BreakdownTable::new(&["Type", "Value"]);
    table.label = Some(label.to_owned());
    table.rows = rows;
    table
}

/// `breakdown[damageType.."TakenDamage"]` and `breakdown.totalTakenDamage`
/// (`CalcDefence.lua:2381-2428`). `shares[src][dst]` is the damage of `src` that the player takes
/// as `dst`, and `taken` is the damage taken of each type.
pub(in crate::calc) fn taken_damage(
    b: &mut Breakdowns,
    types: &[&str],
    shares: &[Vec<f64>],
    taken: &[f64],
) {
    for (dst, name) in types.iter().enumerate() {
        let mut rows = vec![vec![(*name).to_owned(), d(shares[dst][dst])]];
        for (src, source) in types.iter().enumerate() {
            let damage = shares[src][dst];
            if src != dst && damage > 0.0 {
                rows.push(vec![(*source).to_owned(), d(damage)]);
            }
        }
        b.entry(format!("{name}TakenDamage")).tables = vec![type_value_table("Taken", rows)];
    }
    let rows = types
        .iter()
        .zip(taken)
        .map(|(name, value)| vec![(*name).to_owned(), d(*value)])
        .collect();
    let label = "Total damage taken from the enemy after taken as";
    b.entry("totalTakenDamage").tables = vec![type_value_table(label, rows)];
}

/// The modifiers of the damage over time taken of one type.
pub(in crate::calc) struct DotTaken<'a> {
    pub damage_type: &'a str,
    pub resist: f64,
    pub reduction: f64,
    pub inc: f64,
    pub more: f64,
    pub total: f64,
}

/// `breakdown[damageType.."TakenDotMult"]` (`CalcDefence.lua:2482-2491`).
pub(in crate::calc) fn taken_dot_mult(b: &mut Breakdowns, dot: &DotTaken<'_>) {
    let mut lines = Vec::new();
    let reduction = 1.0 - dot.reduction / 100.0;
    let lower = dot.damage_type.to_lowercase();
    MultiChain::new(None)
        .label("DoT Multiplier:")
        .factor(
            format!("{} ^8(resistance)", f(1.0 - dot.resist / 100.0, 2)),
            1.0 - dot.resist / 100.0,
        )
        .factor(
            format!("{} ^8({lower} damage reduction)", f(reduction, 2)),
            reduction,
        )
        .factor(
            format!(
                "{} ^8(increased/reduced damage taken)",
                f(1.0 + dot.inc / 100.0, 2)
            ),
            1.0 + dot.inc / 100.0,
        )
        .factor(
            format!("{} ^8(more/less damage taken)", f(dot.more, 2)),
            dot.more,
        )
        .total(format!("= {}", f(dot.total, 2)))
        .write(&mut lines);
    b.set(format!("{}TakenDotMult", dot.damage_type), lines);
}
