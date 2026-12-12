//! Hit damage of each damage type, its effective DPS modifier, and the average hit
//! (`CalcOffence.lua` `calcDamage`, `:3383-3700`, `:3850-3905`, `CalcBreakdown.lua` `effMult`).

use pob_core::breakdown::lua_format::{d, f, g, ne, num};
use pob_core::breakdown::{Breakdowns, CalcBreakdown, MultiChain};
use pob_core::calc_mode::tabulated_mods;
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

/// Base damage of one type: the damage of the weapon or the skill, and the added damage.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct BaseDamage {
    /// Damage of the weapon or the skill.
    pub source: (f64, f64),
    /// Whether the source is a weapon.
    pub from_weapon: bool,
    /// Multiplier of the damage of the source.
    pub multiplier: f64,
    pub added: (f64, f64),
    pub effectiveness: f64,
    /// Multiplier of the added damage.
    pub added_mult: f64,
}

impl BaseDamage {
    /// The base damage (`<Type>MinBase` and `<Type>MaxBase`).
    #[must_use]
    pub(in crate::calc) fn total(&self) -> (f64, f64) {
        let added = |value: f64| value * self.effectiveness * self.added_mult;
        (
            self.source.0 * self.multiplier + added(self.added.0),
            self.source.1 * self.multiplier + added(self.added.1),
        )
    }
}

/// The lines of the base damage of one type (`CalcOffence.lua:3399-3423`).
#[must_use]
pub(in crate::calc) fn base_lines(base: &BaseDamage) -> Vec<String> {
    let (min, max) = base.total();
    if min == 0.0 || max == 0.0 {
        return Vec::new();
    }
    let mut lines = vec!["Base damage:".to_owned()];
    let mut plus = "";
    if base.source.0 != 0.0 || base.source.1 != 0.0 {
        let from = if base.from_weapon { "weapon" } else { "skill" };
        lines.push(format!(
            "{} to {} ^8(base damage from {from})",
            d(base.source.0),
            d(base.source.1)
        ));
        if ne(base.multiplier, 1.0) {
            lines.push(format!(
                "x {} ^8(base damage multiplier)",
                f(base.multiplier, 2)
            ));
        }
        plus = "+ ";
    }
    if base.added.0 != 0.0 || base.added.1 != 0.0 {
        lines.push(format!(
            "{plus}{} to {} ^8(added damage)",
            d(base.added.0),
            d(base.added.1)
        ));
        if ne(base.effectiveness, 1.0) {
            lines.push(format!(
                "x {} ^8(damage effectiveness)",
                f(base.effectiveness, 2)
            ));
        }
        if ne(base.added_mult, 1.0) {
            lines.push(format!(
                "x {} ^8(added damage multiplier)",
                f(base.added_mult, 2)
            ));
        }
    }
    lines.push(format!("= {} to {}", f(min, 1), f(max, 1)));
    lines
}

/// The share of one damage type that converts to, and that is gained as, the type that it
/// becomes.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct Conversion {
    pub converted: f64,
    pub gain: f64,
    pub destination: &'static str,
}

/// A row of `breakdown.damageTypes` (`calcDamage`, `CalcOffence.lua:95-128`). `scaled` has the
/// base damage and its increased and more multipliers; without it, the type only has damage from
/// other types.
#[must_use]
pub(in crate::calc) fn damage_row(
    kind: &str,
    scaled: Option<((f64, f64), f64, f64)>,
    added: (f64, f64),
    conversion: Option<Conversion>,
) -> Vec<String> {
    let round = |value: f64| num((value + 0.5).floor());
    let converted = added.0 != 0.0 || added.1 != 0.0;
    let source = if converted {
        format!("{} to {}", round(added.0), round(added.1))
    } else {
        String::new()
    };
    let percent = |value: f64, text: &str, show: bool| {
        conversion.filter(|_| show).map_or_else(String::new, |c| {
            format!("{}% {text} {}", d(value * 100.0), c.destination)
        })
    };
    let Some(((min, max), inc, more)) = scaled else {
        let (to, gained) = conversion.map_or((0.0, 0.0), |c| (c.converted, c.gain));
        return vec![
            kind.to_owned(),
            String::new(),
            String::new(),
            String::new(),
            source.clone(),
            source,
            percent(to, "to", true),
            percent(gained, "gained as", true),
        ];
    };
    let (to, gained) = conversion.map_or((0.0, 0.0), |c| (c.converted, c.gain));
    vec![
        kind.to_owned(),
        format!("{} to {}", num(min), num(max)),
        if ne(inc, 1.0) {
            format!("x {}", num(inc))
        } else {
            String::new()
        },
        if ne(more, 1.0) {
            format!("x {}", num(more))
        } else {
            String::new()
        },
        source,
        format!(
            "{} to {}",
            round(min * inc * more + added.0),
            round(max * inc * more + added.1)
        ),
        percent(to, "to", to > 0.0),
        percent(gained, "gained as", gained > 0.0),
    ]
}

/// Enemy resistance against one damage type, and what changes it (`breakdown.effMult`).
#[derive(Debug, Clone, Default)]
pub(in crate::calc) struct Resistance {
    pub resist: f64,
    pub pen: f64,
    pub taken_inc: f64,
    pub taken_more: f64,
    /// The resistance that applies, when it is not of the damage type, such as `Your Fire
    /// Resistance`.
    pub source: Option<String>,
    pub use_res: bool,
    pub invert_chance: f64,
    pub effective: f64,
    pub inverted: f64,
    /// The effective DPS modifier.
    pub mult: f64,
}

/// `breakdown.effMult` (`CalcBreakdown.lua:107-153`).
#[must_use]
pub(in crate::calc) fn eff_mult(kind: &str, res: &Resistance) -> Vec<String> {
    let mut out = Vec::new();
    let form = if kind == "Physical" {
        "physical damage reduction"
    } else {
        "resistance"
    };
    if let Some(source) = res.source.as_deref().filter(|source| *source != kind) {
        out.push(format!("Enemy {form}: {}% ^8({source})", d(res.resist)));
    } else if res.resist != 0.0 {
        out.push(format!("Enemy {form}: {}%", d(res.resist)));
    }
    if res.invert_chance != 0.0 && res.use_res {
        inverted_lines(&mut out, res);
    } else if res.pen != 0.0 || !res.use_res {
        penetration_lines(&mut out, res);
    }
    if res.use_res {
        MultiChain::new(None)
            .label("Effective DPS modifier:")
            .factor(
                format!("{} ^8({form})", f(1.0 - res.effective / 100.0, 2)),
                1.0 - res.effective / 100.0,
            )
            .factor(
                format!(
                    "{} ^8(increased/reduced damage taken)",
                    f(1.0 + res.taken_inc / 100.0, 2)
                ),
                1.0 + res.taken_inc / 100.0,
            )
            .factor(
                format!("{} ^8(more/less damage taken)", f(res.taken_more, 2)),
                res.taken_more,
            )
            .total(format!("= {}", f(res.mult, 3)))
            .write(&mut out);
    } else {
        out.push("Effective DPS modifier:".to_owned());
        out.push(format!(
            "= {} ^8(increased/reduced damage taken)",
            f(res.mult, 3)
        ));
    }
    out
}

/// The effective resistance of hits that can invert it.
fn inverted_lines(out: &mut Vec<String>, res: &Resistance) {
    let capped = if ne(res.inverted, -res.resist) {
        ", capped at 100% resistance"
    } else {
        ""
    };
    out.push("Effective resistance:".to_owned());
    out.push(format!(
        "{}% ^8(non-inverted hit after penetration)",
        g(res.resist - res.pen)
    ));
    out.push(format!(
        "{}% ^8(inverted hit after penetration{capped})",
        g(res.inverted - res.pen)
    ));
    out.push(format!(
        "= {}% ^8(weighted average from {}% inversion chance)",
        g(res.effective),
        f(res.invert_chance * 100.0, 0)
    ));
}

/// The effective resistance after penetration, or ignored.
fn penetration_lines(out: &mut Vec<String>, res: &Resistance) {
    out.push("Effective resistance:".to_owned());
    out.push(format!("{}% ^8(resistance)", d(res.resist)));
    if res.pen < 0.0 {
        out.push(format!("+ {}% ^8(penetration)", d(-res.pen)));
    } else if res.pen > 0.0 {
        out.push(format!("- {}% ^8(penetration)", d(res.pen)));
    }
    if res.use_res {
        out.push(format!("= {}%", d(res.resist - res.pen)));
    } else {
        out.push("x 0% ^8(resistance ignored)".to_owned());
        out.push("= 0%".to_owned());
    }
}

/// Multipliers of the hit damage of every type (upstream's `allMult` without the conversion).
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc) struct HitScale {
    /// Chance in percent to deal double damage, and triple damage.
    pub double: f64,
    pub triple: f64,
    pub ruthless: f64,
    pub fist_of_war: f64,
    /// Effect of exerting warcries, and whether it is the maximum effect.
    pub warcry: (f64, bool),
}

/// The lines of the hit damage of one type (`CalcOffence.lua:3452-3481`, `:3648-3659`).
pub(in crate::calc) fn hit_lines(
    out: &mut Vec<String>,
    (min, max): (f64, f64),
    kept: f64,
    scale: &HitScale,
) {
    out.push("Hit damage:".to_owned());
    out.push(format!("{} to {} ^8(total damage)", d(min), d(max)));
    if ne(kept, 1.0) {
        out.push(format!(
            "x {} ^8({}% converted to other damage types)",
            g(kept),
            g((1.0 - kept) * 100.0)
        ));
    }
    let double = scale.double / 100.0;
    let triple = 2.0 * scale.triple / 100.0;
    match (double != 0.0, triple != 0.0) {
        (true, true) => out.push(format!(
            "x {} ^8(1 + {} + {} multiplier from {}% chance to deal double damage and {}% \
             chance to deal triple damage)",
            f(1.0 + double + triple, 2),
            f(double, 2),
            f(triple, 2),
            f(scale.double, 1),
            d(scale.triple)
        )),
        (true, false) => out.push(format!(
            "x {} ^8(multiplier from {}% chance to deal double damage)",
            f(1.0 + double, 2),
            d(scale.double)
        )),
        (false, true) => out.push(format!(
            "x {} ^8(multiplier from {}% chance to deal triple damage)",
            f(1.0 + triple, 2),
            d(scale.triple)
        )),
        (false, false) => {}
    }
    if ne(scale.ruthless, 1.0) {
        out.push(format!(
            "x {} ^8(ruthless blow effect modifier)",
            f(scale.ruthless, 2)
        ));
    }
    if ne(scale.fist_of_war, 1.0) {
        out.push(format!(
            "x {} ^8(fist of war effect modifier)",
            f(scale.fist_of_war, 2)
        ));
    }
    let (warcry, max) = scale.warcry;
    if ne(warcry, 1.0) {
        let kind = if max { "max " } else { "" };
        out.push(format!(
            "x {} ^8(aggregated {kind}warcry exerted effect modifier)",
            f(warcry, 2)
        ));
    }
}

/// `breakdown[damageType]` of a type that the skill cannot deal, with the modifiers that disable
/// it (`CalcOffence.lua:1955-1961` and `3690-3694`).
pub(in crate::calc) fn cannot_deal(
    b: &mut Breakdowns,
    kind: &str,
    (db, cfg): (&dyn ModStore, &EvalConfig),
) {
    let names = [&format!("DealNo{kind}"), "DealNoDamage"];
    b.set_breakdown(
        kind,
        CalcBreakdown {
            mods: tabulated_mods(db, cfg, Some(ModType::Flag), &names),
            ..CalcBreakdown::lines(vec![format!("You can't deal {kind} damage")])
        },
    );
}

/// Adds `Portion of total damage` to `breakdown[damageType]` (`CalcOffence.lua:3757`).
pub(in crate::calc) fn portion(b: &mut Breakdowns, kind: &str, portion: f64) {
    b.entry(kind)
        .lines
        .push(format!("Portion of total damage: {}%", d(portion)));
}

/// Sets `breakdown[damageType]` to `lines` and its damage types table to `rows`.
pub(in crate::calc) fn set_type(
    b: &mut Breakdowns,
    kind: &str,
    lines: Vec<String>,
    rows: Vec<Vec<String>>,
) {
    let mut table = pob_core::breakdown::BreakdownTable::damage_types();
    table.rows = rows;
    b.set_breakdown(
        kind,
        CalcBreakdown {
            lines,
            tables: vec![table],
            ..CalcBreakdown::default()
        },
    );
}

/// Totals of the hits of one pass: minimum, maximum, and average.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc) struct Totals {
    pub min: f64,
    pub max: f64,
    pub average: f64,
    /// `DamageRolls` of the pass.
    pub rolls: f64,
}

/// `breakdown.AverageHit` (`CalcOffence.lua:3853-3876`).
pub(in crate::calc) fn average_hit(
    b: &mut Breakdowns,
    (hit, crit): (&Totals, &Totals),
    (crit_chance, crit_lucky): (f64, bool),
    average: f64,
) {
    let mut lines = Vec::new();
    let rolls = hit.rolls.abs() + 2.0;
    let crit_rolls = crit.rolls.abs() + 2.0;
    let [hit_rolls, hit_less] = [rolls, rolls - 1.0].map(d);
    if hit.rolls > 0.0 {
        lines.push(format!(
            "(1/{hit_rolls}) x {} + ({hit_less}/{hit_rolls}) x {} = {} ^8(average from non-crits)",
            d(hit.min),
            d(hit.max),
            f(hit.average, 1)
        ));
    }
    if hit.rolls < 0.0 {
        lines.push(format!(
            "({hit_less}/{hit_rolls}) x {} + (1/{hit_rolls}) x {} = {} ^8(average from non-crits)",
            d(hit.min),
            d(hit.max),
            f(hit.average, 1)
        ));
    }
    if hit.rolls > 0.0 || crit.rolls > 0.0 || crit_lucky {
        lines.push(format!(
            "(1/{}) x {} + ({}/{}) x {} = {} ^8(average from crits)",
            d(crit_rolls),
            d(crit.min),
            d(crit_rolls - 1.0),
            d(crit_rolls),
            d(crit.max),
            f(crit.average, 1)
        ));
        lines.push(String::new());
    }
    if hit.rolls < 0.0 && !crit_lucky {
        lines.push(format!(
            "({hit_less}/{hit_rolls}) x {} + (1/{hit_rolls}) x {} = {} ^8(average from crits)",
            d(crit.min),
            d(crit.max),
            f(crit.average, 1)
        ));
        lines.push(String::new());
    }
    let chance = crit_chance / 100.0;
    lines.push(format!(
        "{} x (1 - {}) ^8(damage from non-crits)",
        f(hit.average, 1),
        f(chance, 4)
    ));
    lines.push(format!(
        "+ {} x {} ^8(damage from crits)",
        f(crit.average, 1),
        f(chance, 4)
    ));
    lines.push(format!("= {}", f(average, 1)));
    b.set("AverageHit", lines);
}

/// `breakdown.AverageDamage` of one pass (`CalcOffence.lua:3877-3883`).
pub(in crate::calc) fn average_damage(
    b: &mut Breakdowns,
    label: &str,
    (average_hit, hit_chance, average): (f64, f64, f64),
) {
    if hit_chance >= 100.0 {
        return;
    }
    b.set(
        "AverageDamage",
        vec![
            format!("{label}:"),
            format!("{} ^8(average hit)", f(average_hit, 1)),
            format!("x {} ^8(chance to hit)", f(hit_chance / 100.0, 2)),
            format!("= {}", f(average, 1)),
        ],
    );
}

/// `breakdown.AverageDamage` of an attack with both weapons (`CalcOffence.lua:4071-4091`).
pub(in crate::calc) fn both_average_damage(
    b: &mut Breakdowns,
    (main, off): (f64, f64),
    double_hits: bool,
    average: f64,
) {
    let both = if double_hits {
        format!(
            "{} + {} ^8(skill hits with both weapons at once)",
            f(main, 1),
            f(off, 1)
        )
    } else {
        format!(
            "({} + {}) / 2 ^8(skill alternates weapons)",
            f(main, 1),
            f(off, 1)
        )
    };
    b.set(
        "AverageDamage",
        vec![
            "Both weapons:".to_owned(),
            both,
            format!("= {}", f(average, 1)),
        ],
    );
}

/// What upstream's `breakdown.AverageBurstDamage` reads (`CalcOffence.lua:3885-3904`).
pub(in crate::calc) struct Burst {
    pub average_hit: f64,
    pub hit_chance: f64,
    pub average_damage: f64,
    pub hits: f64,
    pub penalty: f64,
    pub total: f64,
}

/// `breakdown.AverageBurstDamage` (`CalcOffence.lua:3885-3904`).
pub(in crate::calc) fn burst(b: &mut Breakdowns, burst: &Burst) {
    if burst.total <= 0.0 {
        return;
    }
    let chance = |lines: &mut Vec<String>| {
        if burst.hit_chance < 100.0 {
            lines.push(format!(
                "x {} ^8(chance to hit)",
                f(burst.hit_chance / 100.0, 2)
            ));
        }
    };
    let mut lines = vec![format!("{} ^8(average hit)", f(burst.average_hit, 1))];
    chance(&mut lines);
    if burst.penalty < 1.0 {
        lines.push(format!(
            "x {} ^8(number of repeats)",
            f(burst.hits - 1.0, 2)
        ));
        lines.push(format!("x {} ^8(repeat penalty)", f(burst.penalty, 2)));
        lines.push(format!(
            "= {} ^8(repeat damage total)",
            f(burst.total - burst.average_damage, 1)
        ));
        lines.push(String::new());
        lines.push(format!("+ {} ^8(first hit)", f(burst.average_hit, 1)));
        chance(&mut lines);
    } else {
        lines.push(format!("x {} ^8(number of hits)", f(burst.hits, 2)));
    }
    lines.push(format!("= {} ^8(total burst damage)", f(burst.total, 1)));
    b.set("AverageBurstDamage", lines);
}
