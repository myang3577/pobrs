//! Life and mana reservation by skills (`CalcPerform.lua:2046-2172`).

use pob_core::breakdown::lua_format::{d, ne, num};
use pob_core::breakdown::{BreakdownTable, Breakdowns, CalcBreakdown};

use crate::calc::buffs::reservation::{ReservationTerms, Reserved};

const POOLS: [&str; 2] = ["Mana", "Life"];

/// Lua `round(value, 4)`.
fn round4(value: f64) -> f64 {
    (value * 10_000.0 + 0.5).floor() / 10_000.0
}

/// `"x "..value` when `shown`, or an absent cell.
fn factor(shown: bool, value: f64) -> String {
    if shown {
        format!("x {}", num(value))
    } else {
        String::new()
    }
}

/// Starts `breakdown.<Pool>Reserved` and `breakdown.<Pool>ReservationEfficiency` empty.
pub(in crate::calc) fn start(b: &mut Breakdowns) {
    for pool in POOLS {
        b.set_breakdown(
            format!("{pool}Reserved"),
            CalcBreakdown {
                lines: Vec::new(),
                tables: vec![BreakdownTable::reservations()],
                radius: None,
            },
        );
        b.set_breakdown(
            format!("{pool}ReservationEfficiency"),
            CalcBreakdown {
                lines: Vec::new(),
                tables: vec![BreakdownTable::new(&[
                    "Skill",
                    "Inc/red",
                    "More/less",
                    "Efficiency",
                ])],
                radius: None,
            },
        );
    }
}

fn push_row(b: &mut Breakdowns, name: &str, row: Vec<String>) {
    if let Some(table) = b.entry(name).tables.first_mut() {
        table.rows.push(row);
    }
}

/// The rows of one skill (`CalcPerform.lua:2132-2172`), mana first.
pub(in crate::calc) fn skill(
    b: &mut Breakdowns,
    skill: &str,
    reserved: &[Reserved; 2],
    terms: &[ReservationTerms; 2],
) {
    for ((pool, reserved), terms) in POOLS.into_iter().zip(reserved).zip(terms) {
        if reserved.flat == 0.0 && reserved.percent == 0.0 {
            continue;
        }
        let efficiency = terms.efficiency;
        let sign = if efficiency.trunc() >= 0.0 { "+" } else { "" };
        let total = 1.0 / ((1.0 + efficiency / 100.0) * terms.efficiency_more);
        push_row(
            b,
            &format!("{pool}ReservationEfficiency"),
            vec![
                skill.to_owned(),
                format!("{sign}{}%", d(efficiency)),
                factor(ne(terms.efficiency_more, 1.0), terms.efficiency_more),
                format!("x {}", num(round4(total))),
            ],
        );
        let row = |base: String, total: String| {
            vec![
                skill.to_owned(),
                base,
                factor(ne(terms.mult, 1.0), terms.mult),
                factor(ne(terms.more(), 1.0), terms.more()),
                factor(terms.inc != 0.0, 1.0 + terms.inc / 100.0),
                factor(efficiency != 0.0, round4(100.0 / (100.0 + efficiency))),
                factor(ne(terms.efficiency_more, 1.0), terms.efficiency_more),
                total,
            ]
        };
        let name = format!("{pool}Reserved");
        if reserved.flat != 0.0 {
            let cells = row(num(terms.base_flat), num(reserved.flat));
            push_row(b, &name, cells);
        }
        if reserved.percent != 0.0 {
            let base = format!("{}%", num(terms.base_percent));
            let cells = row(base, format!("{}%", num(reserved.percent)));
            push_row(b, &name, cells);
        }
    }
}
