//! The base leech of a pass (`breakdown.leechBase`, `CalcBreakdown.lua:206-383`).

use pob_core::breakdown::lua_format::{d, f, ne};
use pob_core::breakdown::{BreakdownTable, CalcBreakdown};

/// Colors of the damage types (`colorCodes`; physical has the normal color).
const TYPE_COLORS: [&str; 5] = ["^xC8C8C8", "^xADAA47", "^x3F6DB3", "^xB97123", "^xD02090"];
/// The damage types in upstream's order.
const TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

/// The leech of one damage type of a hit.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc) struct LeechTypeRow {
    /// Least and most damage of the type.
    pub damage: (f64, f64),
    /// Least and most share of the type in the hit.
    pub share: (f64, f64),
    /// Least and most damage that leeches, under the damage cap.
    pub leechable: (f64, f64),
    /// Leech percent of the type.
    pub percent: f64,
}

/// The rolls of the strongest leech instance (`rollData` of `calcEffectiveInstanceRoll`).
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc) struct LeechRolls {
    /// Instances of critical hits and instances that roll as hits.
    pub instances: (f64, f64),
    /// Expected amount of critical hits and of hits.
    pub amounts: (f64, f64),
    /// Expected roll of critical hits and of hits, between 0 and 1.
    pub factors: (f64, f64),
}

/// The values of the base leech of one resource of a pass.
#[derive(Debug, Clone, Default)]
pub(in crate::calc) struct LeechBase {
    /// Critical hit chance, between 0 and 1.
    pub crit_chance: f64,
    /// Least, most, and average leech of a hit, then of a critical hit.
    pub hit: (f64, f64, f64),
    pub crit: (f64, f64, f64),
    /// Leech duration and hits per second.
    pub duration: f64,
    pub hit_rate: f64,
    /// Leech instances, and the instances that recover at once.
    pub instances: f64,
    pub active_instances: f64,
    /// Chance that a critical hit made the strongest instance.
    pub crit_active_chance: f64,
    pub instant_proportion: f64,
    /// Effective base leech, and its least and most roll.
    pub effective: f64,
    pub base: (f64, f64),
    /// Most damage of a hit, and the leech damage cap.
    pub max_hit: f64,
    pub cap: f64,
    /// Whether the skill shows the average damage of a use (`showAverage`).
    pub show_average: bool,
    pub rolls: Option<LeechRolls>,
    /// The damage types of a hit, then of a critical hit (`None` for a type without damage).
    pub rows: [[Option<LeechTypeRow>; 5]; 2],
}

/// `floor(x + 0.5)`.
fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// `formatLeechRange`.
fn range((min, max): (f64, f64)) -> String {
    let (min, max) = (round(min), round(max));
    if ne(min, max) {
        format!("{} - {}", d(min), d(max))
    } else {
        d(max)
    }
}

/// `appendLeechRollLines`.
fn roll_lines(
    out: &mut Vec<String>,
    (header, count): (&str, Option<String>),
    (min, max): (f64, f64),
    (instances, factor, effective): (f64, f64, f64),
    single: &str,
) {
    if !out.is_empty() {
        out.push(String::new());
    }
    out.push(header.to_owned());
    out.extend(count);
    let (min, max) = (round(min), round(max));
    if ne(min, max) {
        let percent = factor * 100.0;
        if instances > 1.0 {
            out.push(format!(
                "{} / ({} + 1) = {}% ^8(expected roll)",
                f(instances, 2),
                f(instances, 2),
                f(percent, 1)
            ));
        } else {
            out.push(format!("50.0% ^8(expected roll; {single})"));
        }
        out.push(format!(
            "{} + ({} - {}) x {}% ^8(min + (max - min) x expected roll)",
            d(min),
            d(max),
            d(min),
            f(percent, 1)
        ));
    }
    out.push(format!("= {}", d(round(effective))));
}

/// `buildLeechDamageTypeTable`.
fn table(rows: &[Option<LeechTypeRow>; 5], damage: &str, label: Option<&str>) -> BreakdownTable {
    let mut table = BreakdownTable::new(&[
        "Damage Type",
        damage,
        "Hit Share",
        "Leechable Dmg",
        "Leech %",
        "Base Leech",
    ]);
    table.label = label.map(str::to_owned);
    for (index, row) in rows.iter().enumerate() {
        let Some(row) = row else {
            continue;
        };
        let (share_min, share_max) = (row.share.0 * 100.0, row.share.1 * 100.0);
        let share = if (share_max - share_min).abs() > 0.05 {
            format!("{}% - {}%", f(share_min, 1), f(share_max, 1))
        } else {
            format!("{}%", f(share_max, 1))
        };
        let leeches = row.percent > 0.0;
        let base = (
            row.leechable.0 * row.percent / 100.0,
            row.leechable.1 * row.percent / 100.0,
        );
        table.rows.push(vec![
            format!("{}{}^7", TYPE_COLORS[index], TYPES[index]),
            range(row.damage),
            share,
            if leeches {
                range(row.leechable)
            } else {
                "0".to_owned()
            },
            if leeches {
                format!("{}%", f(row.percent, 2))
            } else {
                "0%".to_owned()
            },
            if leeches { range(base) } else { "0".to_owned() },
        ]);
    }
    table
}

/// `breakdown[res.."LeechBase"]` and `breakdown[res.."LeechBaseCrit"]`.
pub(in crate::calc) fn base(leech: &LeechBase) -> (CalcBreakdown, Option<CalcBreakdown>) {
    let crit = leech.crit_chance;
    let (hit_min, hit_max, hit_avg) = leech.hit;
    let (crit_min, crit_max, crit_avg) = leech.crit;
    let differs = crit > 0.0
        && crit < 1.0
        && (ne(round(crit_avg), round(hit_avg))
            || ne(round(crit_min), round(hit_min))
            || ne(round(crit_max), round(hit_max)));
    let mut out = Vec::new();
    instance_lines(&mut out, leech, differs);
    if leech.instant_proportion >= 1.0 {
        out.push("Effective Base Leech (average hit; 100% instant):".to_owned());
        out.push(format!("= {}", d(round(leech.effective))));
    } else if differs {
        both_rolls(&mut out, leech);
    } else {
        one_roll(&mut out, leech);
    }
    let [hits, crits] = &leech.rows;
    let mut main = CalcBreakdown::lines(out);
    if differs {
        main.tables
            .push(table(hits, "Hit Dmg", Some("Non-Crit Hits")));
        let mut second = CalcBreakdown::default();
        second
            .tables
            .push(table(crits, "Crit Dmg", Some("Critical Hits")));
        return (main, Some(second));
    }
    main.tables.push(if crit >= 1.0 {
        table(crits, "Crit Dmg", None)
    } else {
        table(hits, "Hit Dmg", None)
    });
    (main, None)
}

/// The lines of the damage cap and of the active instances.
fn instance_lines(out: &mut Vec<String>, leech: &LeechBase, differs: bool) {
    let crit = leech.crit_chance;
    if leech.max_hit > leech.cap {
        out.push(format!(
            "^8Hit damage is capped at {} for leech",
            d(leech.cap)
        ));
        if crit > 0.0 && crit < 1.0 && !differs {
            out.push("^8Critical hits have no added effect due to damage cap".to_owned());
        }
        out.push(String::new());
    }
    let active = leech.active_instances;
    if active <= 0.0 || leech.show_average {
        return;
    }
    out.push(
        if active > 1.0 {
            "Overlapping Instances:"
        } else {
            "Active Instances:"
        }
        .to_owned(),
    );
    out.push(format!("{}s ^8(leech duration)", f(leech.duration, 2)));
    out.push(format!("x {} ^8(hits per second)", f(leech.hit_rate, 2)));
    out.push(format!("= {}", f(active, 2)));
    if active < 1.0 {
        out.push(format!(
            "^8({}% leech uptime; non-overlapping instances use average roll)",
            f(active * 100.0, 1)
        ));
    }
}

/// The roll of hits, or of critical hits when every hit is critical.
fn one_roll(out: &mut Vec<String>, leech: &LeechBase) {
    let crit_branch = leech.crit_chance >= 1.0 || (leech.hit.1 <= 0.0 && leech.crit.1 > 0.0);
    let (instances, factor) = leech.rolls.map_or((leech.active_instances, 0.5), |rolls| {
        if crit_branch {
            (rolls.instances.0, rolls.factors.0)
        } else {
            (rolls.instances.1, rolls.factors.1)
        }
    });
    let single = if leech.show_average {
        "single use"
    } else {
        "<= 1 active instance"
    };
    roll_lines(
        out,
        ("Effective Base Leech:", None),
        leech.base,
        (instances, factor, leech.effective),
        single,
    );
}

/// The rolls of hits and of critical hits, when critical hits leech another amount.
fn both_rolls(out: &mut Vec<String>, leech: &LeechBase) {
    let (hit_min, hit_max, _) = leech.hit;
    let (crit_min, crit_max, _) = leech.crit;
    let active = leech.active_instances;
    let total = leech.instances;
    let crit = leech.crit_chance;
    let rolls = leech.rolls;
    let hit_instances = rolls.map_or(if hit_max > 0.0 { active } else { 0.0 }, |r| r.instances.1);
    let crit_instances = rolls.map_or(if crit_max > 0.0 { total * crit } else { 0.0 }, |r| {
        r.instances.0
    });
    let (crit_amount, hit_amount) = rolls.map_or((0.0, 0.0), |r| r.amounts);
    let (crit_factor, hit_factor) = rolls.map_or((0.5, 0.5), |r| r.factors);
    let non_crit_count = (!leech.show_average).then(|| {
        format!(
            "{} ^8(active instances when no hit crits)",
            f(hit_instances, 2)
        )
    });
    let crit_count = (!leech.show_average).then(|| {
        format!(
            "{} x {}% = {} ^8(crit instances)",
            f(total, 2),
            f(crit * 100.0, 1),
            f(crit_instances, 2)
        )
    });
    let non_crit_single = if leech.show_average {
        "single use"
    } else {
        "<= 1 active instance"
    };
    let crit_single = if leech.show_average {
        "single use"
    } else {
        "<= 1 crit instance"
    };
    roll_lines(
        out,
        ("Non-Crit Base Leech:", non_crit_count),
        (hit_min, hit_max),
        (hit_instances, hit_factor, hit_amount),
        non_crit_single,
    );
    roll_lines(
        out,
        ("Crit Base Leech:", crit_count),
        (crit_min, crit_max),
        (crit_instances, crit_factor, crit_amount),
        crit_single,
    );
    let chance = leech.crit_active_chance;
    let crit_portion = if leech.show_average {
        format!(
            "+ {} x {}% ^8(crit chance)",
            d(round(crit_amount)),
            f(chance * 100.0, 1)
        )
    } else {
        format!(
            "+ {} x {}% ^8(chance of >= 1 crit in {} instances)",
            d(round(crit_amount)),
            f(chance * 100.0, 1),
            f(active.max(1.0), 2)
        )
    };
    out.extend([
        String::new(),
        "Effective Base Leech:".to_owned(),
        format!(
            "{} x {}% ^8(non-crit portion)",
            d(round(hit_amount)),
            f((1.0 - chance) * 100.0, 1)
        ),
        crit_portion,
        format!("= {}", d(round(leech.effective))),
    ]);
}
