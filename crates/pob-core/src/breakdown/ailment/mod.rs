//! Ailment breakdowns that upstream writes the same way for both games (`calcAilmentDamage` and
//! the non-damaging ailments of `CalcOffence.lua`).

mod enemy;
#[cfg(test)]
mod tests;

pub use enemy::{DotMitigation, dot_eff_mult, duration_lines};

use super::calc::{BreakdownTable, Breakdowns, CalcBreakdown};
use super::lua_format::{d, f, ne, num};

/// `colorCodes.NEGATIVE`.
const NEGATIVE: &str = "^xDD0022";

/// Adds `lines` to the breakdown `name`, after an empty line when it has lines.
pub fn append(b: &mut Breakdowns, name: &str, lines: Vec<String>) {
    let entry = b.entry(name);
    if !entry.lines.is_empty() {
        entry.lines.push(String::new());
    }
    entry.lines.extend(lines);
}

/// The line of the ailment mode of the configuration.
#[must_use]
pub fn mode_line(crits_only: bool) -> String {
    let mode = if crits_only {
        "Crits Only"
    } else {
        "Average Damage"
    };
    format!("Ailment mode: {mode} ^8(can be changed in the Configuration tab)")
}

/// The chance and the source damage of one application of an ailment (`calcAilmentDamage`).
#[derive(Debug, Clone, Copy)]
pub struct Application {
    /// Chance in percent on a hit and on a critical hit.
    pub chances: (f64, f64),
    /// Critical hit chance of the source, in percent.
    pub crit_chance: f64,
    /// Source damage of a hit and of a critical hit.
    pub damage: (f64, f64),
    /// `<ailment>AsThoughDealing`.
    pub source_mult: f64,
}

impl Application {
    /// Chance from hits, chance from critical hits.
    fn chance_from(&self) -> (f64, f64) {
        let crit = self.crit_chance / 100.0;
        (self.chances.0 * (1.0 - crit), self.chances.1 * crit)
    }

    /// Base damage from hits and from critical hits.
    fn base_from(&self) -> (f64, f64) {
        let (hit, crit) = self.chance_from();
        let total = hit + crit;
        (self.damage.0 * hit / total, self.damage.1 * crit / total)
    }

    /// Chance that a hit applies the ailment.
    #[must_use]
    pub fn chance(&self) -> f64 {
        let (hit, crit) = self.chance_from();
        hit + crit
    }

    /// The base damage (`baseVal`).
    #[must_use]
    pub fn base(&self) -> f64 {
        let (hit, crit) = self.base_from();
        hit + crit
    }

    /// The lines of the chance.
    fn chance_lines(&self) -> Vec<String> {
        let (on_hit, on_crit) = self.chances;
        let mut lines = vec![
            format!("Chance on Non-crit: {}%", d(on_hit)),
            format!("Chance on Crit: {}%", d(on_crit)),
        ];
        if ne(on_hit, on_crit) {
            let crit = self.crit_chance / 100.0;
            lines.push("Combined chance:".to_owned());
            lines.push(format!(
                "{} x (1 - {}) ^8(chance from non-crits)",
                d(on_hit),
                f(crit, 4)
            ));
            lines.push(format!(
                "+ {} x {} ^8(chance from crits)",
                d(on_crit),
                f(crit, 4)
            ));
            lines.push(format!(
                "= {}",
                f(on_hit * (1.0 - crit) + on_crit * crit, 2)
            ));
        }
        lines
    }

    /// The lines of the source damage. `total` titles the total, and `crit_chance` is the
    /// critical hit chance of the pass.
    fn source_lines(&self, total: &str, crit_chance: f64) -> Vec<String> {
        let (hit, crit) = self.damage;
        let mult = self.source_mult;
        let mut lines = Vec::new();
        if !ne(hit, crit) || crit_chance == 0.0 {
            lines.push(total.to_owned());
            lines.push(format!("{} ^8(source damage)", f(hit, 1)));
        } else {
            self.share_lines(&mut lines, total);
        }
        if mult > 1.0 {
            lines.push(format!(
                "x {} ^8(inflicting as though dealing more damage)",
                f(mult, 2)
            ));
            lines.push(format!("= {}", f(self.base() * mult, 1)));
        }
        lines
    }

    /// The source damage of hits and of critical hits, and their total.
    fn share_lines(&self, lines: &mut Vec<String>, total: &str) {
        let (base_hit, base_crit) = self.base_from();
        let (from_hit, from_crit) = self.chance_from();
        let single = !ne(self.source_mult, 1.0);
        let shares = [
            ("Non-crits", self.damage.0, (base_hit, from_hit), base_crit),
            ("Crits", self.damage.1, (base_crit, from_crit), base_hit),
        ];
        for (title, damage, (base, from), other) in shares.into_iter().filter(|s| s.2.0 > 0.0) {
            let kind = title.to_lowercase();
            lines.push(format!("Damage from {title}:"));
            lines.push(format!("{} ^8(source damage from {kind})", f(damage, 1)));
            lines.push(format!(
                "x {} ^8(portion of instances created by {kind})",
                f(from / (from_hit + from_crit), 3)
            ));
            if single || other != 0.0 {
                lines.push(format!("= {}", f(base, 1)));
            }
        }
        if base_hit > 0.0 && base_crit > 0.0 {
            lines.push(total.to_owned());
            lines.push(format!("{} + {}", f(base_hit, 1), f(base_crit, 1)));
            if single {
                lines.push(format!("= {}", f(self.base(), 1)));
            }
        }
    }
}

/// Where `calcAilmentDamage` writes: the names of the chance and of the damage, the label of the
/// pass of an attack, the title of the total, and the critical hit chance of the pass.
#[derive(Debug, Clone, Copy)]
pub struct ApplicationTarget<'a> {
    /// Name of the breakdown of the chance, such as `MainHand.ShockChance`.
    pub chance: &'a str,
    /// Name of the breakdown of the damage, such as `MainHand.ShockDPS`.
    pub damage: &'a str,
    /// `Main Hand` or `Off Hand` for an attack.
    pub label: Option<&'a str>,
    /// Title of the total, such as `Total damage:`.
    pub total: &'a str,
    /// Critical hit chance of the pass, in percent.
    pub crit_chance: f64,
}

/// The breakdowns of the chance and of the source damage of an application
/// (`calcAilmentDamage`).
pub fn application(b: &mut Breakdowns, target: ApplicationTarget<'_>, app: &Application) {
    let label = target.label.map(|label| format!("{label}:"));
    let (from_hit, from_crit) = app.chance_from();
    if from_hit + from_crit != 0.0 {
        let mut lines: Vec<String> = label.iter().cloned().collect();
        lines.extend(app.chance_lines());
        append(b, target.chance, lines);
    }
    if app.base() > 0.0 {
        let mut lines: Vec<String> = label.into_iter().collect();
        lines.extend(app.source_lines(target.total, target.crit_chance));
        append(b, target.damage, lines);
    }
}

/// The last line of the DPS of an ailment, with the lines of the cap when it applies.
pub fn capped_dps(lines: &mut Vec<String>, name: &str, uncapped: f64, capped: f64) {
    if ne(capped, uncapped) {
        lines.push(format!("= {} ^8(Uncapped raw {name} DPS)", f(uncapped, 1)));
        lines.push(over_cap_line(&format!("Raw {name}"), uncapped, capped));
        lines.push(format!("= {} ^8(Capped {name} DPS)", d(capped)));
    } else {
        lines.push(format!("= {} ^8per second", f(capped, 1)));
    }
}

fn over_cap_line(what: &str, uncapped: f64, capped: f64) -> String {
    format!(
        "^8({what} DPS is {NEGATIVE}overcapped ^8by^7 {} ^8:^7 {}%^8)",
        f(uncapped - capped, 0),
        f((uncapped - capped) / capped * 100.0, 1)
    )
}

/// The share of the maximum DPS and the range of the DPS of an ailment. The ranges are
/// uncapped and capped.
pub fn dps_range(
    lines: &mut Vec<String>,
    name: &str,
    dps: f64,
    (min, min_capped): (f64, f64),
    (max, max_capped): (f64, f64),
) {
    lines.push(format!(
        "{}% of Maximum {name} DPS",
        f(dps / max_capped * 100.0, 2)
    ));
    lines.push(String::new());
    lines.push("DPS Range:".to_owned());
    let uncapped = if ne(max_capped, max) || ne(min_capped, min) {
        "Uncapped "
    } else {
        ""
    };
    lines.push(format!(
        "{} to {} ^8({uncapped}{name} DPS Range)",
        f(min, 0),
        f(max, 0)
    ));
    if ne(min_capped, min) {
        lines.push(over_cap_line(&format!("Raw Min {name}"), min, min_capped));
    }
    if ne(max_capped, max) {
        lines.push(over_cap_line(&format!("Raw Max {name}"), max, max_capped));
    }
    if !uncapped.is_empty() {
        lines.push(format!(
            "{} to {} ^8(Capped {name} DPS Range)",
            f(min_capped, 0),
            f(max_capped, 0)
        ));
    }
}

/// The steps of the duration of a damaging ailment.
#[derive(Debug, Clone, Copy)]
pub struct DamagingDuration<'a> {
    /// Base duration.
    pub base: f64,
    /// Duration modifier.
    pub modifier: f64,
    /// Rate modifier and its text, such as `burn rate modifier`.
    pub rate: (f64, &'a str),
    /// `debuffDurationMult`.
    pub debuff: f64,
    /// Duration.
    pub total: f64,
}

/// The lines of the duration of a damaging ailment.
#[must_use]
pub fn damaging_duration(duration: &DamagingDuration<'_>) -> Vec<String> {
    let mut lines = vec![format!("{}s ^8(base duration)", f(duration.base, 2))];
    if ne(duration.modifier, 1.0) {
        lines.push(format!(
            "x {} ^8(duration modifier)",
            f(duration.modifier, 2)
        ));
    }
    let (rate, text) = duration.rate;
    if ne(rate, 1.0) {
        lines.push(format!("/ {} ^8({text})", f(rate, 2)));
    }
    debuff_line(&mut lines, duration.debuff);
    lines.push(format!("= {}s", f(duration.total, 2)));
    lines
}

fn debuff_line(lines: &mut Vec<String>, debuff: f64) {
    if ne(debuff, 1.0) {
        lines.push(format!(
            "/ {} ^8(debuff expires slower/faster)",
            f(1.0 / debuff, 2)
        ));
    }
}

/// The steps of the duration of a non-damaging ailment.
#[derive(Debug, Clone, Copy)]
pub struct AilmentDuration<'a> {
    /// `Main Hand` or `Off Hand` for an attack.
    pub label: Option<&'a str>,
    /// Base duration.
    pub base: f64,
    /// Increased duration, in percent.
    pub inc: f64,
    /// More duration.
    pub more: f64,
    /// `debuffDurationMult`.
    pub debuff: f64,
    /// Duration.
    pub total: f64,
}

/// The lines of the duration of a non-damaging ailment.
#[must_use]
pub fn ailment_duration(duration: &AilmentDuration<'_>) -> Vec<String> {
    let mut lines: Vec<String> = duration
        .label
        .map(|label| format!("{label}:"))
        .into_iter()
        .collect();
    lines.push(format!("{}s ^8(base duration)", f(duration.base, 2)));
    if duration.inc != 0.0 {
        lines.push(format!(
            "x {} ^8(increased/reduced duration)",
            f(1.0 + duration.inc / 100.0, 2)
        ));
    }
    if ne(duration.more, 1.0) {
        lines.push(format!("x {} ^8(more/less duration)", f(duration.more, 2)));
    }
    debuff_line(&mut lines, duration.debuff);
    lines.push(format!("= {}s", f(duration.total, 2)));
    lines
}

/// The values of the table of the effect of a non-damaging ailment by ailment threshold.
pub struct EffectTable<'a> {
    /// Name of the ailment, such as `Shock`.
    pub ailment: &'a str,
    /// The effects that the table always shows (`effList`).
    pub effects: &'a [f64],
    /// Minimum, maximum, current, and desired effect.
    pub limits: [f64; 4],
    /// Decimal places of the effect.
    pub precision: i32,
    /// Whether the current effect on the enemy adds to the effect.
    pub ramping: bool,
    /// The ailment threshold of the enemy, and the kind of the enemy, such as `Pinnacle`.
    pub threshold: (f64, &'a str),
    /// The effect for the threshold of the enemy.
    pub enemy_effect: f64,
    /// The threshold for an effect.
    pub thresh: &'a dyn Fn(f64) -> f64,
    /// Text under the table.
    pub footer: Option<String>,
}

/// The table of the effect of a non-damaging ailment by ailment threshold.
#[must_use]
pub fn effect_table(table: &EffectTable<'_>) -> BreakdownTable {
    let current = table.limits[2];
    let mut out = BreakdownTable::new(&["Ailment Threshold", &format!("{} Effect", table.ailment)]);
    out.label = Some(if current > 0.0 && table.ramping {
        format!(
            "Resulting ailment effect ^8(with a ^7{}% ^8{} on the enemy)^7",
            num(current),
            table.ailment
        )
    } else {
        "Resulting ailment effect".to_owned()
    });
    out.footer.clone_from(&table.footer);
    out.rows = effect_list(table)
        .into_iter()
        .map(|value| effect_row(table, value))
        .collect();
    out
}

/// The effects of the rows, in order.
fn effect_list(table: &EffectTable<'_>) -> Vec<f64> {
    let [min, maximum, current, desired] = table.limits;
    let mut effects = table.effects.to_vec();
    let has = |list: &[f64], value: f64| list.iter().any(|item| !ne(*item, value));
    if min != 0.0 {
        effects.push(min);
    }
    if table.threshold.0 > 0.0 {
        effects.push(table.enemy_effect);
    }
    if !has(&effects, maximum) {
        effects.push(maximum);
    }
    if current > 0.0 && !has(&effects, current) {
        effects.push(current);
    }
    if desired > 0.0 && !has(&effects, desired) && current == 0.0 {
        effects.push(desired);
    }
    effects.sort_by(f64::total_cmp);
    effects
}

/// The row of one effect: the threshold for it, and the effect with its labels.
fn effect_row(table: &EffectTable<'_>, value: f64) -> Vec<String> {
    let [min, maximum, current, desired] = table.limits;
    let (threshold, enemy) = table.threshold;
    let thresh = (table.thresh)(value);
    let whole = value / value.floor();
    let scale = 10_f64.powi(table.precision);
    let value = (value * scale).floor() / scale;
    let boss = if ne((thresh + 0.5).floor(), (threshold + 0.5).floor()) {
        String::new()
    } else {
        format!(" ^8({enemy})")
    };
    let labels: Vec<&str> = [
        (current, "current"),
        (desired, "desired"),
        (maximum, "maximum"),
        (min, "minimum"),
    ]
    .into_iter()
    .filter(|(limit, _)| !ne(whole, 1.0) && value != 0.0 && !ne(value, *limit))
    .map(|(_, label)| label)
    .collect();
    let labels = if labels.is_empty() {
        String::new()
    } else {
        format!(" ^8({})", labels.join(", "))
    };
    let places = usize::try_from(table.precision).unwrap_or(0);
    vec![
        format!("{}{boss}", d(thresh)),
        format!("{}%{labels}", f(value, places)),
    ]
}

/// Sets the breakdown `name` to its lines and the table of the effect of a non-damaging ailment.
pub fn set_effect_table(b: &mut Breakdowns, name: &str, table: BreakdownTable) {
    let entry: &mut CalcBreakdown = b.entry(name);
    entry.tables = vec![table];
}
