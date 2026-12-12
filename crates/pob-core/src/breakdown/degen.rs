//! Degeneration of the build and of the enemy, and net regeneration, which upstream writes the
//! same way for both games (`CalcDefence.lua`).

use super::calc::{BreakdownTable, Breakdowns, CalcBreakdown};
use super::lua_format::f;

/// Damage types in upstream order (`dmgTypeList`).
const DAMAGE_TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

/// Degeneration of one type that is taken as another type.
pub struct DegenRow {
    /// `Config`, `Default`, or the ailment, for the degeneration of the enemy.
    pub source: Option<String>,
    /// Index of the base damage type.
    pub from: usize,
    /// Index of the damage type that is taken.
    pub to: usize,
    /// Degeneration of the base type per second.
    pub base: f64,
    /// Percent that is taken as the other type.
    pub percent: f64,
    /// Multiplier of the damage over time taken.
    pub mult: f64,
}

/// `breakdown.TotalBuildDegen` and `breakdown[type.."BuildDegen"]`, or `breakdown.TotalDegen`
/// and `breakdown[type.."EnemyDegen"]` (`CalcDefence.lua:3416-3466`, `3505-3655`).
pub fn degen_tables(b: &mut Breakdowns, (total, typed): (&str, &str), rows: &[DegenRow]) {
    let source = rows.first().is_some_and(|row| row.source.is_some());
    let head: &[&str] = if source { &["Source"] } else { &[] };
    let mut columns = head.to_vec();
    columns.extend([
        "Base Type",
        "Final Type",
        "Base",
        "Taken As Percent",
        "Multiplier",
        "Total",
    ]);
    let mut total_table = BreakdownTable::new(&columns);
    let mut tables: [Option<BreakdownTable>; 5] = Default::default();
    for row in rows {
        let cells = [
            f(row.base, 1),
            format!("x {}%", f(row.percent, 2)),
            format!("x {}", f(row.mult, 2)),
            f(row.base * (row.percent / 100.0) * row.mult, 1),
        ];
        let mut prefix: Vec<String> = row.source.iter().cloned().collect();
        prefix.push(DAMAGE_TYPES[row.from].to_owned());
        let mut full = prefix.clone();
        full.push(DAMAGE_TYPES[row.to].to_owned());
        full.extend(cells.iter().cloned());
        total_table.rows.push(full);
        let table = tables[row.to].get_or_insert_with(|| {
            let mut columns = head.to_vec();
            columns.extend([
                "Base Type",
                "Base",
                "Taken As Percent",
                "Multiplier",
                "Total",
            ]);
            BreakdownTable::new(&columns)
        });
        prefix.extend(cells);
        table.rows.push(prefix);
    }
    let single = |table| CalcBreakdown {
        lines: Vec::new(),
        tables: vec![table],
        radius: None,
        mods: Vec::new(),
    };
    b.set_breakdown(total, single(total_table));
    for (kind, table) in DAMAGE_TYPES.into_iter().zip(tables) {
        if let Some(table) = table {
            b.set_breakdown(format!("{kind}{typed}"), single(table));
        }
    }
}

/// The degeneration of each pool by one damage type.
#[derive(Debug, Clone, Copy, Default)]
pub struct PoolDegen {
    /// Degeneration of life.
    pub life: f64,
    /// Degeneration of mana.
    pub mana: f64,
    /// Degeneration of energy shield.
    pub energy_shield: f64,
}

/// One pool of the net regeneration: its regeneration, recoup, and loss over time.
#[derive(Debug, Clone, Copy)]
pub struct NetPool {
    /// Regeneration per second.
    pub regen: f64,
    /// Average recoup per second.
    pub recoup: f64,
    /// Average loss over time per second.
    pub loss: f64,
    /// Net regeneration per second.
    pub net: f64,
}

/// `breakdown.NetLifeRegen`, `NetManaRegen`, and `NetEnergyShieldRegen`, or the `Comprehensive`
/// ones (`CalcDefence.lua:3470-3530`, `3660-3776` of `PoE` 1). `prefix` is `""` or
/// `"Comprehensive"`; `degen` has the degeneration of each type that has some.
pub fn net_regen(
    b: &mut Breakdowns,
    prefix: &str,
    degen: &[Option<PoolDegen>; 5],
    pools: &[NetPool; 3],
) {
    let names = [
        ("Life", "life"),
        ("Mana", "mana"),
        ("EnergyShield", "energy shield"),
    ];
    let pick = [
        |p: &PoolDegen| p.life,
        |p: &PoolDegen| p.mana,
        |p: &PoolDegen| p.energy_shield,
    ];
    for (((key, label), get), pool) in names.into_iter().zip(pick).zip(pools) {
        let mut table = BreakdownTable::new(&["Type", "Degen"]);
        let title = if key == "EnergyShield" {
            "Energy Shield"
        } else {
            key
        };
        table.label = Some(format!("Total {title} Degen"));
        let mut total = 0.0;
        for (kind, value) in DAMAGE_TYPES.into_iter().zip(degen) {
            if let Some(value) = value {
                total += get(value);
                table.rows.push(vec![kind.to_owned(), f(get(value), 2)]);
            }
        }
        let mut lines = vec![format!("{} ^8(total {label} regen)", f(pool.regen, 1))];
        if pool.recoup != 0.0 {
            lines.push(format!(
                "+ {} ^8(average {label} recoup)",
                f(pool.recoup, 1)
            ));
        }
        lines.push(format!("- {} ^8(total {label} degen)", f(total, 1)));
        if pool.loss != 0.0 {
            lines.push(format!(
                "- {} ^8(average {label} lost over time)",
                f(pool.loss, 1)
            ));
        }
        lines.push(format!("= {}", f(pool.net, 1)));
        b.set_breakdown(
            format!("{prefix}Net{key}Regen"),
            CalcBreakdown {
                lines,
                tables: vec![table],
                radius: None,
                mods: Vec::new(),
            },
        );
    }
}

/// `breakdown.TotalNetRegen`, or the `Comprehensive` one: the net regeneration of each pool, by
/// its name, such as `Mana`, and the total.
pub fn total_net_regen(b: &mut Breakdowns, prefix: &str, pools: &[(&str, f64)]) {
    let total: f64 = pools.iter().map(|(_, net)| net).sum();
    let mut lines: Vec<String> = pools
        .iter()
        .enumerate()
        .map(|(index, (name, net))| {
            let plus = if index == 0 { "" } else { "+ " };
            format!("{plus}Net {name} Regen: {}", f(*net, 1))
        })
        .collect();
    lines.push(format!("= Total Net Regen: {}", f(total, 1)));
    b.set(format!("{prefix}TotalNetRegen"), lines);
}
