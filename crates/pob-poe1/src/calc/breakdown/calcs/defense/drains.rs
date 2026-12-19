//! Resources that a hit drains, and the maximum hit (`CalcDefence.lua` `incomingDamageBreakdown`,
//! `calcs.buildDefenceEstimations`).

use pob_core::breakdown::lua_format::{d, f, ne};
use pob_core::breakdown::{BreakdownTable, Breakdowns, CalcBreakdown};

use super::color;

const DAMAGE_TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

/// Most ally pools that take damage before the player (`allyLifePoolList`).
const ALLY_POOLS: usize = 9;

/// Resources that one damage type of a hit drains (`resourcesLostToTypeDamage`). A resource that
/// lost less than 1 is `None`.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc) struct ResourceLoss {
    /// Ally pools, in the order of the active pools.
    pub allies: [Option<f64>; ALLY_POOLS],
    pub aegis: Option<f64>,
    pub shared_elemental_aegis: Option<f64>,
    pub shared_aegis: Option<f64>,
    pub guard: Option<f64>,
    pub shared_guard: Option<f64>,
    pub ward: Option<f64>,
    pub energy_shield: Option<f64>,
    pub mana: Option<f64>,
    pub life_loss_prevented: Option<f64>,
    /// Life, which is 0 or more when the hit reached life.
    pub life: Option<f64>,
    pub overkill: Option<f64>,
}

/// An ally pool: its name, life, and life after the hit.
pub(in crate::calc) struct AllyDrain {
    pub label: &'static str,
    pub life: f64,
    pub remaining: f64,
}

/// The pools before and after a hit, as `(before, after)`.
pub(in crate::calc) struct Drained<'a> {
    pub allies: Vec<AllyDrain>,
    /// Aegis of each type after the hit.
    pub aegis: [f64; 5],
    pub shared_elemental_aegis: (f64, f64),
    pub shared_aegis: (f64, f64),
    /// Guard of each type after the hit.
    pub guard: [f64; 5],
    pub shared_guard: (f64, f64),
    pub ward: f64,
    pub energy_shield: (f64, f64),
    pub mana: (f64, f64),
    /// Life loss that is taken over time instead.
    pub life_loss: f64,
    pub life: (f64, f64),
    pub overkill: f64,
    pub lost: &'a [ResourceLoss; 5],
}

/// `incomingDamageBreakdown`: the resources that a hit drains.
pub(in crate::calc) fn incoming(lines: &mut Vec<String>, pools: &Drained<'_>) {
    for ally in &pools.allies {
        lines.push(format!(
            "\t{} {}{} ^7({} remaining)",
            d(ally.life - ally.remaining),
            color::GEM,
            ally.label,
            d(ally.remaining)
        ));
    }
    for (index, kind) in DAMAGE_TYPES.into_iter().enumerate() {
        if let Some(lost) = pools.lost[index].aegis {
            lines.push(format!(
                "\t{} {}{kind} Aegis charge ^7({} remaining)",
                d(lost),
                color::GEM,
                d(pools.aegis[index])
            ));
        }
    }
    let (before, after) = pools.shared_elemental_aegis;
    if ne(before, after) {
        lines.push(format!(
            "\t{} {}Elemental Aegis charge ^7({} remaining)",
            d(before - after),
            color::GEM,
            d(after)
        ));
    }
    let (before, after) = pools.shared_aegis;
    if before > 0.0 {
        lines.push(format!(
            "\t{} {}Shared Aegis charge ^7({} remaining)",
            d(before - after),
            color::GEM,
            d(after)
        ));
    }
    guard_lines(lines, pools);
    if pools.ward > 0.0 {
        lines.push(format!("\t{} {}Ward", d(pools.ward), color::WARD));
    }
    for ((before, after), color, name) in [
        (pools.energy_shield, color::ES, "Energy Shield"),
        (pools.mana, color::MANA, "Mana"),
    ] {
        if ne(before, after) && before > 0.0 {
            lines.push(format!(
                "\t{} {color}{name} ^7({} remaining)",
                d(before - after),
                d(after)
            ));
        }
    }
    if pools.life_loss > 0.0 {
        lines.push(format!(
            "\t{} {}Life ^7Loss Prevented",
            d(pools.life_loss),
            color::LIFE
        ));
    }
    let (before, after) = pools.life;
    lines.push(format!(
        "\t{} {}Life ^7({} remaining)",
        d(before - after),
        color::LIFE,
        d(after)
    ));
    if pools.overkill >= 1.0 {
        lines.push(format!(
            "\t{} {}Overkill damage",
            d(pools.overkill),
            color::NEGATIVE
        ));
    }
}

fn guard_lines(lines: &mut Vec<String>, pools: &Drained<'_>) {
    for (index, kind) in DAMAGE_TYPES.into_iter().enumerate() {
        if let Some(lost) = pools.lost[index].guard {
            lines.push(format!(
                "\n\t{} {}{kind} Guard charge ^7({} remaining)",
                d(lost),
                color::SCOURGE,
                d(pools.guard[index])
            ));
        }
    }
    let (before, after) = pools.shared_guard;
    if before > 0.0 {
        lines.push(format!(
            "\t{} {}Shared Guard charge ^7({} remaining)",
            d(before - after),
            color::SCOURGE,
            d(after)
        ));
    }
}

/// The hit of one type: the damage, the multiplier, and the damage taken.
pub(in crate::calc) struct TypeHit {
    pub damage: f64,
    pub mult: f64,
    pub taken: f64,
}

/// `breakdown.totalTakenHit` and `breakdown[damageType.."TakenHit"]` (`CalcDefence.lua:3786-3900`).
pub(in crate::calc) fn taken_hit(
    b: &mut Breakdowns,
    hits: &[TypeHit; 5],
    labels: &[&'static str],
    pools: &Drained<'_>,
) {
    let mut table = BreakdownTable::new(&["Type", "Incoming", "Mult", "Value"]);
    table.label = Some("Total damage taken after mitigation".to_owned());
    for (kind, hit) in DAMAGE_TYPES.into_iter().zip(hits) {
        table.rows.push(vec![
            kind.to_owned(),
            format!("{} incoming damage", f(hit.damage, 1)),
            format!("x {} damage mult", f(hit.mult, 3)),
            d(hit.taken.ceil()),
        ]);
    }
    let mut lines = vec!["Such a hit would drain the following resources:".to_owned()];
    incoming(&mut lines, pools);
    b.set_breakdown(
        "totalTakenHit",
        CalcBreakdown {
            lines,
            tables: vec![table],
            radius: None,
            mods: Vec::new(),
        },
    );
    for (index, (kind, hit)) in DAMAGE_TYPES.into_iter().zip(hits).enumerate() {
        let mut lines = vec![
            format!("Final {kind} Damage taken:"),
            format!("{} incoming damage", f(hit.damage, 1)),
            format!("x {} damage mult", f(hit.mult, 3)),
            format!("= {}", f(hit.taken, 1)),
            "This part of the hit drains the following resources:".to_owned(),
        ];
        let total = type_lines(&mut lines, kind, &pools.lost[index], labels);
        lines.push(format!("\t^8({} total)", d(total)));
        b.set(format!("{kind}TakenHit"), lines);
    }
}

/// The resources that one type drains, and their sum.
fn type_lines(
    lines: &mut Vec<String>,
    kind: &str,
    lost: &ResourceLoss,
    labels: &[&'static str],
) -> f64 {
    let mut total = 0.0;
    let mut add = |lines: &mut Vec<String>, value: Option<f64>, text: &dyn Fn(String) -> String| {
        if let Some(value) = value {
            total += value;
            lines.push(text(d(value)));
        }
    };
    for (label, value) in labels.iter().zip(lost.allies) {
        add(lines, value, &|n| format!("\t{n} {}{label}", color::GEM));
    }
    let gem = color::GEM;
    add(lines, lost.aegis, &|n| {
        format!("\t{n} {gem}{kind} Aegis charge")
    });
    add(lines, lost.shared_elemental_aegis, &|n| {
        format!("\t{n} {gem}Elemental Aegis charge")
    });
    add(lines, lost.shared_aegis, &|n| {
        format!("\t{n} {gem}Shared Aegis charge")
    });
    let scourge = color::SCOURGE;
    add(lines, lost.guard, &|n| {
        format!("\n\t{n} {scourge}{kind} Guard charge")
    });
    add(lines, lost.shared_guard, &|n| {
        format!("\t{n} {scourge}Shared Guard charge")
    });
    add(lines, lost.ward, &|n| format!("\t{n} {}Ward", color::WARD));
    add(lines, lost.energy_shield, &|n| {
        format!("\t{n} {}Energy Shield", color::ES)
    });
    add(lines, lost.mana, &|n| format!("\t{n} {}Mana", color::MANA));
    let positive = |value: Option<f64>| value.filter(|value| *value > 0.0);
    add(lines, positive(lost.life_loss_prevented), &|n| {
        format!("\t{n} {}Life ^7Loss Prevented", color::LIFE)
    });
    add(lines, positive(lost.life), &|n| {
        format!("\t{n} {}Life", color::LIFE)
    });
    add(lines, lost.overkill, &|n| {
        format!("\t{n} {}Overkill damage", color::NEGATIVE)
    });
    total
}

/// One part of the maximum hit: the type it is taken as, its share, the pool of the type, and
/// the damage before and after mitigation.
pub(in crate::calc) struct MaxHitPart {
    pub kind: &'static str,
    pub conversion: f64,
    pub pool: f64,
    pub incoming: f64,
    pub taken: f64,
}

/// The maximum hit of one type and how it was found.
pub(in crate::calc) struct MaxHit {
    pub hit: f64,
    pub enemy_mult: f64,
    pub approximate: bool,
}

/// `breakdown[damageType.."MaximumHitTaken"]` (`CalcDefence.lua:3338-3384`).
pub(in crate::calc) fn max_hit(
    b: &mut Breakdowns,
    kind: &str,
    (max, parts): (&MaxHit, &[MaxHitPart]),
    pools: &Drained<'_>,
) {
    let mut table = BreakdownTable::new(&["Type", "Pool", "Incoming", "Multi", "Taken"]);
    table.label = Some("Maximum hit damage breakdown".to_owned());
    let mut full = 0.0;
    for part in parts {
        full += part.taken;
        table.rows.push(vec![
            format!("{}% as {}", d(part.conversion), part.kind),
            d(part.pool),
            f(part.incoming, 0),
            format!("x{}", f(part.taken / part.incoming, 3)),
            f(part.taken, 0),
        ]);
    }
    let full_mult = full / max.hit / max.enemy_mult;
    let mut lines = vec![
        "^8Maximum hit is calculated in reverse -".to_owned(),
        "^8from health pools, via damage reductions, to the max hit:".to_owned(),
        format!("{} ^8(used pool)", d(full)),
    ];
    if ne((full_mult * 100.0 + 0.5).floor() / 100.0, 1.0) {
        lines.push(format!(
            "/ {} ^8(modifiers to damage taken)",
            f(full_mult, 2)
        ));
    }
    if ne(max.enemy_mult, 1.0) {
        lines.push(format!(
            "/ {} ^8(modifiers to enemy damage)",
            f(max.enemy_mult, 2)
        ));
    }
    let approximate = if max.approximate {
        " (approximate)"
    } else {
        ""
    };
    lines.push(format!(
        "= {} ^8maximum survivable enemy damage{approximate}",
        f(max.hit, 0)
    ));
    lines.push("^8Such a hit would drain the following resources:".to_owned());
    incoming(&mut lines, pools);
    b.set_breakdown(
        format!("{kind}MaximumHitTaken"),
        CalcBreakdown {
            lines,
            tables: vec![table],
            radius: None,
            mods: Vec::new(),
        },
    );
}
