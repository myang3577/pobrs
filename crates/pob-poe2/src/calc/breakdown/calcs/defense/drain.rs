//! The pools that one hit drains (`incomingDamageBreakdown`, `CalcDefence.lua:701-770`), the
//! damage taken from a hit (`CalcDefence.lua:4251-4352`), and the maximum hit taken
//! (`CalcDefence.lua:3763-3810`).

use pob_core::breakdown::lua_format::{d, f, ne};
use pob_core::breakdown::{BreakdownTable, Breakdowns};

use super::colors;

/// Names of the allies that take damage before the player, as the breakdowns write them.
pub(in crate::calc) const ALLIES: [&str; 3] = ["Spectre", "Totem", "Companion"];

/// What the damage of one type took from each pool.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc) struct TypeDrain {
    /// Life of the allies in the order of `ALLIES`.
    pub allies: [f64; 3],
    pub aegis: f64,
    pub elemental_aegis: f64,
    pub shared_aegis: f64,
    pub guard: f64,
    pub shared_guard: f64,
    pub energy_shield: f64,
    /// Damage that Eternal Life prevented.
    pub eternal_life: f64,
    pub mana: f64,
    /// Life loss that the player takes over time instead.
    pub life_loss: f64,
    pub life: f64,
    pub ward: f64,
    pub overkill: f64,
}

/// The pools of the player before and after a hit.
#[derive(Debug, Clone, Default)]
pub(in crate::calc) struct Drain {
    /// What the damage of each type took, by damage type.
    pub types: [TypeDrain; 5],
    /// Life of the allies before the hit, and after it.
    pub allies: [(f64, f64); 3],
    /// Aegis of each damage type that remains.
    pub aegis: [f64; 5],
    /// Elemental and shared aegis before and after the hit.
    pub elemental_aegis: (f64, f64),
    pub shared_aegis: (f64, f64),
    /// Guard of each damage type that remains.
    pub guard: [f64; 5],
    pub shared_guard: (f64, f64),
    pub energy_shield: (f64, f64),
    pub mana: (f64, f64),
    pub life: (f64, f64),
    pub ward: (f64, f64),
    /// Life loss that the player takes over time instead.
    pub life_loss: f64,
    pub overkill: f64,
}

/// `\t<amount> <color><name> ^7(<remaining> remaining)`.
fn left(lines: &mut Vec<String>, color: &str, name: &str, (before, after): (f64, f64)) {
    lines.push(format!(
        "\t{} {color}{name} ^7({} remaining)",
        d(before - after),
        d(after)
    ));
}

/// Adds the lines of the pools that the hit drained (`incomingDamageBreakdown`).
pub(in crate::calc) fn resources(lines: &mut Vec<String>, drain: &Drain, types: &[&str; 5]) {
    for (name, pool) in ALLIES.iter().zip(drain.allies) {
        if pool.0 > 0.0 {
            left(lines, colors::GEM, &format!("Total {name} Life"), pool);
        }
    }
    for (index, name) in types.iter().enumerate() {
        let lost = drain.types[index].aegis;
        if lost >= 1.0 {
            lines.push(format!(
                "\t{} {}{name} Aegis charge ^7({} remaining)",
                d(lost),
                colors::GEM,
                d(drain.aegis[index])
            ));
        }
    }
    let (elemental, elemental_left) = drain.elemental_aegis;
    if ne(elemental, elemental_left) {
        left(
            lines,
            colors::GEM,
            "Elemental Aegis charge",
            drain.elemental_aegis,
        );
    }
    if drain.shared_aegis.0 > 0.0 {
        left(
            lines,
            colors::GEM,
            "Shared Aegis charge",
            drain.shared_aegis,
        );
    }
    for (index, name) in types.iter().enumerate() {
        let lost = drain.types[index].guard;
        if lost >= 1.0 {
            lines.push(format!(
                "\n\t{} {}{name} Guard charge ^7({} remaining)",
                d(lost),
                colors::SCOURGE,
                d(drain.guard[index])
            ));
        }
    }
    if drain.shared_guard.0 > 0.0 {
        left(
            lines,
            colors::SCOURGE,
            "Shared Guard charge",
            drain.shared_guard,
        );
    }
    pool_lines(lines, drain);
}

fn pool_lines(lines: &mut Vec<String>, drain: &Drain) {
    let changed = |(before, after): (f64, f64)| ne(before, after);
    if changed(drain.energy_shield) && drain.energy_shield.0 > 0.0 {
        left(lines, colors::ES, "Energy Shield", drain.energy_shield);
    }
    let eternal_life: f64 = drain.types.iter().map(|lost| lost.eternal_life).sum();
    if eternal_life > 0.0 {
        lines.push(format!(
            "\t{} {}Life change prevented by Eternal Life",
            d(eternal_life),
            colors::POSITIVE
        ));
    }
    if changed(drain.mana) && drain.mana.0 > 0.0 {
        left(lines, colors::MANA, "Mana", drain.mana);
    }
    if drain.life_loss > 0.0 {
        lines.push(format!(
            "\t{} {}Life ^7Loss Prevented",
            d(drain.life_loss),
            colors::LIFE
        ));
    }
    left(lines, colors::LIFE, "Life", drain.life);
    if drain.ward.0 > 0.0 {
        left(lines, colors::WARD, "Runic Ward", drain.ward);
    }
    if drain.overkill >= 1.0 {
        lines.push(format!(
            "\t{} {}Overkill damage",
            d(drain.overkill),
            colors::NEGATIVE
        ));
    }
}

/// The damage of one type that a hit deals.
pub(in crate::calc) struct TypeHit<'a> {
    pub damage_type: &'a str,
    pub incoming: f64,
    pub mult: f64,
    pub taken: f64,
    /// Whether energy shield takes double damage from chaos.
    pub chaos_double: bool,
}

/// `breakdown.totalTakenHit` and `breakdown[damageType.."TakenHit"]` (`CalcDefence.lua:4251-4352`).
pub(in crate::calc) fn taken_hit(
    b: &mut Breakdowns,
    hits: &[TypeHit<'_>; 5],
    drain: &Drain,
    types: &[&str; 5],
) {
    let mut table = BreakdownTable::new(&["Type", "Incoming", "Mult", "Value"]);
    table.label = Some("Total damage taken after mitigation".to_owned());
    for hit in hits {
        table.rows.push(vec![
            hit.damage_type.to_owned(),
            format!("{} incoming damage", f(hit.incoming, 1)),
            format!("x {} damage mult", f(hit.mult, 3)),
            d(hit.taken.ceil()),
        ]);
    }
    let mut lines = vec!["Such a hit would drain the following resources:".to_owned()];
    resources(&mut lines, drain, types);
    let total = b.entry("totalTakenHit");
    total.lines = lines;
    total.tables = vec![table];
    for (hit, lost) in hits.iter().zip(&drain.types) {
        let mut lines = vec![
            format!("Final {} Damage taken:", hit.damage_type),
            format!("{} incoming damage", f(hit.incoming, 1)),
            format!("x {} damage mult", f(hit.mult, 3)),
            format!("= {}", f(hit.taken, 1)),
            "This part of the hit drains the following resources:".to_owned(),
        ];
        let sum = type_lines(&mut lines, hit, lost);
        lines.push(format!("\t^8({} total)", d(sum)));
        b.set(format!("{}TakenHit", hit.damage_type), lines);
    }
}

/// Adds the lines of the pools that the damage of one type drained, and gives their sum.
fn type_lines(lines: &mut Vec<String>, hit: &TypeHit<'_>, lost: &TypeDrain) -> f64 {
    let name = hit.damage_type;
    // Upstream's `and`/`or` chain gives `true`, not the note, for chaos damage.
    let note = if hit.chaos_double { "true" } else { "" };
    // The amount, the least amount that shows, whether it counts in the sum, and the text.
    // Upstream does not list the life of companions here, and lists life above 0.
    let parts = [
        (
            lost.allies[0],
            1.0,
            true,
            format!("\t{}Total Specter Life", colors::GEM),
        ),
        (
            lost.allies[1],
            1.0,
            true,
            format!("\t{}Total Totem Life", colors::GEM),
        ),
        (
            lost.aegis,
            1.0,
            true,
            format!("\t{}{name} Aegis charge", colors::GEM),
        ),
        (
            lost.elemental_aegis,
            1.0,
            true,
            format!("\t{}Elemental Aegis charge", colors::GEM),
        ),
        (
            lost.shared_aegis,
            1.0,
            true,
            format!("\t{}Shared Aegis charge", colors::GEM),
        ),
        (
            lost.guard,
            1.0,
            true,
            format!("\n\t{}{name} Guard charge", colors::SCOURGE),
        ),
        (
            lost.shared_guard,
            1.0,
            true,
            format!("\t{}Shared Guard charge", colors::SCOURGE),
        ),
        (
            lost.energy_shield,
            1.0,
            true,
            format!("\t{}Energy Shield{note}", colors::ES),
        ),
        (
            lost.eternal_life,
            1.0,
            false,
            format!(
                "\t{}Life change prevented by Eternal Life",
                colors::POSITIVE
            ),
        ),
        (lost.mana, 1.0, true, format!("\t{}Mana", colors::MANA)),
        (
            lost.life_loss,
            1.0,
            true,
            format!("\t{}Life ^7Loss Prevented", colors::LIFE),
        ),
        (
            lost.life,
            f64::MIN_POSITIVE,
            true,
            format!("\t{}Life", colors::LIFE),
        ),
        (
            lost.ward,
            1.0,
            true,
            format!("\t{}Runic Ward", colors::WARD),
        ),
        (
            lost.overkill,
            1.0,
            true,
            format!("\t{}Overkill damage", colors::NEGATIVE),
        ),
    ];
    let mut sum = 0.0;
    for (amount, least, counts, text) in parts {
        if amount >= least {
            if counts {
                sum += amount;
            }
            let (head, tail) = text.split_at(text.rfind('\t').map_or(0, |at| at + 1));
            lines.push(format!("{head}{} {tail}", d(amount)));
        }
    }
    sum
}

/// The maximum hit of one damage type.
pub(in crate::calc) struct MaxHit<'a> {
    pub damage_type: &'a str,
    pub value: f64,
    pub enemy_mult: f64,
    /// Whether the value is an approximation of damage taken as several types.
    pub approximate: bool,
    /// Percent of the hit taken as each type, the hit pool of the type, and the damage taken.
    pub parts: Vec<(&'a str, f64, f64, f64)>,
}

/// `breakdown[damageType.."MaximumHitTaken"]` (`CalcDefence.lua:3763-3810`).
pub(in crate::calc) fn max_hit(
    b: &mut Breakdowns,
    hit: &MaxHit<'_>,
    drain: &Drain,
    types: &[&str; 5],
) {
    let mut table = BreakdownTable::new(&["Type", "Pool", "Incoming", "Multi", "Taken"]);
    table.label = Some("Maximum hit damage breakdown".to_owned());
    let mut taken = 0.0;
    for (name, percent, pool, amount) in &hit.parts {
        let incoming = hit.value * hit.enemy_mult * percent / 100.0;
        let amount = if amount.is_nan() { 0.0 } else { *amount };
        taken += amount;
        table.rows.push(vec![
            format!("{}% as {name}", d(*percent)),
            d(*pool),
            f(incoming, 0),
            format!("x{}", f(amount / incoming, 3)),
            f(amount, 0),
        ]);
    }
    let multi = taken / hit.value / hit.enemy_mult;
    let mut lines = vec![
        "^8Maximum hit is calculated in reverse -".to_owned(),
        "^8from health pools, via damage reductions, to the max hit:".to_owned(),
        format!("{} ^8(used pool)", d(taken)),
    ];
    if ne((multi * 100.0).round() / 100.0, 1.0) {
        lines.push(format!("/ {} ^8(modifiers to damage taken)", f(multi, 2)));
    }
    if ne(hit.enemy_mult, 1.0) {
        lines.push(format!(
            "/ {} ^8(modifiers to enemy damage)",
            f(hit.enemy_mult, 2)
        ));
    }
    let approximate = if hit.approximate {
        " (approximate)"
    } else {
        ""
    };
    lines.push(format!(
        "= {} ^8maximum survivable enemy damage{approximate}",
        f(hit.value, 0)
    ));
    lines.push("^8Such a hit would drain the following resources:".to_owned());
    resources(&mut lines, drain, types);
    let entry = b.entry(format!("{}MaximumHitTaken", hit.damage_type));
    entry.lines = lines;
    entry.tables = vec![table];
}
