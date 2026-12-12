//! Recoup after the hits of the enemy, life loss over time, degeneration, and net regeneration
//! (`CalcDefence.lua:3006-3780`).

use pob_core::breakdown::lua_format::{d, f};
use pob_core::breakdown::{BreakdownTable, Breakdowns, CalcBreakdown};

const DAMAGE_TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

/// The recoup of one resource after the hits of the EHP calculation.
pub(in crate::calc) struct RecoupRecovery {
    /// Damage taken, and the elemental damage taken.
    pub damage: (f64, f64),
    /// Recoup of any damage, of elemental damage, and of each type, in percent.
    pub recoup: (f64, f64, [f64; 5]),
    /// Damage taken of each type.
    pub taken: [f64; 5],
    pub total: f64,
    /// Seconds of the recoup.
    pub time: f64,
    /// Pseudo recoup and its duration.
    pub pseudo: (f64, f64),
    /// Pseudo recoup from another resource, and its duration.
    pub extra: Option<(f64, f64)>,
    pub survival: f64,
    /// `<Type>RecoupRecoveryMax` and `Avg`.
    pub max: f64,
    pub avg: f64,
}

/// `breakdown[recoupType.."RecoupRecoveryMax"]` and `Avg` (`CalcDefence.lua:3038-3088`).
pub(in crate::calc) fn recoup_recovery(b: &mut Breakdowns, kind: &str, recoup: &RecoupRecovery) {
    let (damage, elemental) = recoup.damage;
    let (any, elemental_recoup, typed) = recoup.recoup;
    let mut lines = Vec::new();
    let mut parts = Vec::new();
    if any > 0.0 {
        parts.push((String::new(), any));
    }
    if elemental_recoup > 0.0 && elemental > 0.0 {
        parts.push(("elemental ".to_owned(), elemental_recoup));
    }
    for (index, type_name) in DAMAGE_TYPES.into_iter().enumerate() {
        if typed[index] > 0.0 && recoup.taken[index] > 0.0 {
            parts.push((format!("{type_name} "), typed[index]));
        }
    }
    for (index, (what, percent)) in parts.into_iter().enumerate() {
        if index > 0 {
            lines.push(String::new());
        }
        let plus = if index > 0 { "+" } else { "" };
        // Upstream shows the damage of all types for each part.
        lines.push(format!(
            "{plus}{} ^8(total {what}damage taken during ehp calcs)",
            d(damage)
        ));
        lines.push(format!(
            "* {} ^8(percent of damage recouped)",
            f(percent / 100.0, 2)
        ));
    }
    lines.push(format!(
        "= {} ^8(total damage recoup amount)",
        d(recoup.total)
    ));
    let mut avg = lines.clone();
    let mut max = lines;
    max.push(format!(
        "/ {} ^8(over {} seconds)",
        f(recoup.time, 2),
        d(recoup.time)
    ));
    avg.push(format!(
        "/ {} ^8(total time of the recoup (survival time + {} seconds))",
        f(recoup.survival + recoup.time, 2),
        d(recoup.time)
    ));
    let (pseudo, duration) = recoup.pseudo;
    let pseudos = [(pseudo > 0.0).then_some((pseudo, duration)), recoup.extra];
    for (amount, duration) in pseudos.into_iter().flatten() {
        let amount_line = format!(
            "+ {} ^8(total damage mitigated pseudo recoup amount)",
            f(amount, 2)
        );
        max.push(amount_line.clone());
        max.push(format!(
            "/ {} ^8(over {} seconds)",
            f(duration, 2),
            d(duration)
        ));
        avg.push(amount_line);
        avg.push(format!(
            "/ {} ^8(total time of the recoup (survival time + {} seconds)",
            f(recoup.survival + duration, 2),
            d(duration)
        ));
    }
    max.push(format!("= {} per second ^8", f(recoup.max, 2)));
    avg.push(format!("= {} per second ^8", f(recoup.avg, 2)));
    b.set(format!("{kind}RecoupRecoveryMax"), max);
    b.set(format!("{kind}RecoupRecoveryAvg"), avg);
}

/// `breakdown.LifeLossLostMax` and `Avg` (`CalcDefence.lua:3096-3125`): the loss prevented by
/// Progenesis and by Petrified Blood, the share of the latter that is lost, and the survival
/// time.
pub(in crate::calc) fn life_loss(
    b: &mut Breakdowns,
    (over_time, below_half, lost): (f64, f64, f64),
    survival: f64,
) {
    let mut lines = Vec::new();
    if over_time != 0.0 {
        lines.push(format!(
            "( {} ^8(total damage prevented by Progenesis)",
            d(over_time)
        ));
    }
    if below_half != 0.0 {
        let open = if over_time == 0.0 { "(" } else { "+" };
        lines.push(format!(
            "{open} {} ^8(total damage prevented by petrified blood)",
            d(below_half)
        ));
        lines.push(format!(
            "* {} ^8(percent of damage taken from petrified blood)",
            f(lost, 2)
        ));
    }
    let total = over_time + below_half * lost;
    let mut max = lines.clone();
    max.push(format!(") / {} ^8(over 4 seconds)", f(4.0, 2)));
    max.push(format!("= {} per second", f(total / 4.0, 2)));
    let mut avg = lines;
    avg.push(format!(
        ") / {} ^8(total time of the degen (survival time + 4 seconds))",
        f(survival + 4.0, 2)
    ));
    avg.push(format!("= {} per second", f(total / (survival + 4.0), 2)));
    b.set("LifeLossLostMax", max);
    b.set("LifeLossLostAvg", avg);
}

/// `breakdown.netLifeRecoupAndLossLostOverTimeMax` or `Avg` (`CalcDefence.lua:3133-3144`).
pub(in crate::calc) fn net_recoup(b: &mut Breakdowns, name: &str, (recoup, loss): (f64, f64)) {
    b.set(
        name,
        vec![
            format!("{} ^8(total life recouped per second)", f(recoup, 2)),
            format!("- {} ^8(total life taken over time per second)", f(loss, 2)),
            format!("= {} per second", f(recoup - loss, 2)),
        ],
    );
}

/// Degeneration of one type that is taken as another type.
pub(in crate::calc) struct DegenRow {
    /// `Config`, `Default`, or the ailment, for the degeneration of the enemy.
    pub source: Option<String>,
    pub from: usize,
    pub to: usize,
    pub base: f64,
    pub percent: f64,
    pub mult: f64,
}

/// `breakdown.TotalBuildDegen` and `breakdown[type.."BuildDegen"]`, or `breakdown.TotalDegen`
/// and `breakdown[type.."EnemyDegen"]` (`CalcDefence.lua:3416-3466`, `3505-3655`).
pub(in crate::calc) fn degen_tables(
    b: &mut Breakdowns,
    (total, typed): (&str, &str),
    rows: &[DegenRow],
) {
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
pub(in crate::calc) struct PoolDegen {
    pub life: f64,
    pub mana: f64,
    pub energy_shield: f64,
}

/// One pool of the net regeneration: its regeneration, recoup, and loss over time.
pub(in crate::calc) struct NetPool {
    pub regen: f64,
    pub recoup: f64,
    pub loss: f64,
    pub net: f64,
}

/// `breakdown.NetLifeRegen`, `NetManaRegen`, `NetEnergyShieldRegen`, and `TotalNetRegen`, or the
/// `Comprehensive` ones (`CalcDefence.lua:3470-3530`, `3660-3776`). `prefix` is `""` or
/// `"Comprehensive"`; `degen` has the degeneration of each type that has some.
pub(in crate::calc) fn net_regen(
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
            },
        );
    }
    let total = pools[0].net + pools[1].net + pools[2].net;
    b.set(
        format!("{prefix}TotalNetRegen"),
        vec![
            format!("Net Life Regen: {}", f(pools[0].net, 1)),
            format!("+ Net Mana Regen: {}", f(pools[1].net, 1)),
            format!("+ Net Energy Shield Regen: {}", f(pools[2].net, 1)),
            format!("= Total Net Regen: {}", f(total, 1)),
        ],
    );
}
