//! Ailments of the hits of a skill: their chances, source damage, stacks, damage, and duration
//! (`CalcOffence.lua:4205-5700`, `calcAilmentDamage`).

pub(in crate::calc) mod bleed;
pub(in crate::calc) mod hands;
pub(in crate::calc) mod ignite;
pub(in crate::calc) mod non_damaging;
pub(in crate::calc) mod poison;

use pob_core::breakdown::ailment::{self, Application, ApplicationTarget};
use pob_core::breakdown::lua_format::{f, ne};
use pob_core::breakdown::{BreakdownTable, Breakdowns, CalcBreakdown};

/// `colorCodes.CUSTOM`.
const CUSTOM: &str = "^x5CF0BB";

/// The pass of a skill that inflicts ailments: one weapon of an attack, or the skill.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct AilmentPass {
    /// `Main Hand` or `Off Hand` for an attack.
    pub label: Option<&'static str>,
    /// Critical strike chance of the pass, in percent.
    pub crit_chance: f64,
    /// Whether the ailment mode of the configuration is `CRIT`.
    pub crits_only: bool,
}

/// Sets the breakdown `name` to the line of the ailment mode of the configuration.
pub(in crate::calc) fn mode(b: &mut Breakdowns, name: &str, pass: AilmentPass) {
    b.set(name, vec![ailment::mode_line(pass.crits_only)]);
}

/// `breakdown[ailment.."Chance"]` and `breakdown[ailment.."DPS"]` of `calcAilmentDamage`.
pub(in crate::calc) fn application(
    b: &mut Breakdowns,
    pass: AilmentPass,
    ailment: &str,
    app: &Application,
) {
    let chance = format!("{ailment}Chance");
    let damage = format!("{ailment}DPS");
    let target = ApplicationTarget {
        chance: &chance,
        damage: &damage,
        label: pass.label,
        total: "Total damage:",
        crit_chance: pass.crit_chance,
    };
    ailment::application(b, target, app);
}

/// Sets the breakdown `name` to `lines` and an empty damage types table, which the source damage
/// of an ailment fills (`{ damageTypes = { } }`).
pub(in crate::calc) fn source_damage(
    b: &mut Breakdowns,
    name: &str,
    lines: Vec<String>,
    rows: Vec<Vec<String>>,
) {
    let mut table = BreakdownTable::damage_types();
    table.rows = rows;
    b.set_breakdown(
        name,
        CalcBreakdown {
            lines,
            tables: vec![table],
            ..CalcBreakdown::default()
        },
    );
}

/// The lines of the source damage of a type that partly converts to other types
/// (`calcAilmentSourceDamage`).
#[must_use]
pub(in crate::calc) fn converted_source((min, max): (f64, f64), kept: f64) -> Vec<String> {
    if !ne(kept, 1.0) {
        return Vec::new();
    }
    let d = pob_core::breakdown::lua_format::d;
    let g = pob_core::breakdown::lua_format::g;
    vec![
        "Source damage:".to_owned(),
        format!("{} to {} ^8(total damage)", d(min), d(max)),
        format!(
            "x {} ^8({}% converted to other damage types)",
            g(kept),
            g((1.0 - kept) * 100.0)
        ),
        format!("= {} to {}", d(min * kept), d(max * kept)),
    ]
}

/// Words of the breakdown of the average roll of an ailment.
pub(in crate::calc) struct RollWords {
    /// Such as `a Bleed`.
    pub one: &'static str,
    /// Such as `bleed`.
    pub strongest: &'static str,
    /// Such as `Bleed`.
    pub title: &'static str,
    /// Such as `bleeds`.
    pub many: &'static str,
}

/// `breakdown[ailment.."RollAverage"]`: the average roll of the damage of the strongest ailment.
pub(in crate::calc) fn roll_average(
    b: &mut Breakdowns,
    words: &RollWords,
    (stacks, max_stacks): (f64, f64),
    roll: f64,
) {
    let mut lines = vec![
        format!(
            "{CUSTOM}This is the average roll of {} affecting the enemy if you are constantly \
             attacking",
            words.one
        ),
        format!(
            "{CUSTOM}If attacking constantly, your average strongest {} currently achieves \
             ^7{}%{CUSTOM} of its max damage",
            words.strongest,
            f(roll, 2)
        ),
        String::new(),
        format!("Average {} Roll:", words.title),
    ];
    if stacks >= max_stacks {
        lines.push(format!("{} - ({} - 1)/2", f(stacks, 2), f(max_stacks, 2)));
        lines.push(format!("/ ({} + 1)", f(stacks, 2)));
        lines.push(format!("= {}%", f(roll, 2)));
    } else {
        lines.push(format!(
            "50% (averaging <= {} {})",
            pob_core::breakdown::lua_format::d(max_stacks),
            words.many
        ));
    }
    b.set(format!("{}RollAverage", words.title), lines);
}

/// The steps of the damage per second of a damaging ailment after its base damage.
pub(in crate::calc) struct AilmentDps {
    /// Name in the text, such as `Bleed`.
    pub name: &'static str,
    /// Base damage per second.
    pub base: f64,
    pub effect_mod: f64,
    /// Rate modifier and its text.
    pub rate: (f64, &'static str),
    /// Number of active ailments and its text, for an ailment that stacks.
    pub stacks: Option<(f64, &'static str)>,
    pub eff_mult: f64,
    /// Uncapped and capped damage per second.
    pub dps: (f64, f64),
    /// Uncapped and capped minimum and maximum damage per second.
    pub min: (f64, f64),
    pub max: (f64, f64),
}

/// The lines of the damage per second of a damaging ailment, after `title`.
pub(in crate::calc) fn dps_lines(lines: &mut Vec<String>, title: &str, dps: &AilmentDps) {
    let (uncapped, capped) = dps.dps;
    lines.push(String::new());
    lines.push(title.to_owned());
    if ne(dps.base, uncapped) {
        lines.push(format!("{} ^8(base damage per second)", f(dps.base, 1)));
    }
    if ne(dps.effect_mod, 1.0) {
        lines.push(format!(
            "x {} ^8(ailment effect modifier)",
            f(dps.effect_mod, 2)
        ));
    }
    let (rate, rate_text) = dps.rate;
    if ne(rate, 1.0) {
        lines.push(format!("x {} ^8({rate_text})", f(rate, 2)));
    }
    if let Some((stacks, text)) = dps.stacks.filter(|(stacks, _)| ne(*stacks, 1.0)) {
        lines.push(format!("x {} ^8({text})", f(stacks, 2)));
    }
    if ne(dps.eff_mult, 1.0) {
        lines.push(format!(
            "x {} ^8(effective DPS modifier from enemy debuffs)",
            f(dps.eff_mult, 3)
        ));
    }
    ailment::capped_dps(lines, dps.name, uncapped, capped);
    ailment::dps_range(lines, dps.name, capped, dps.min, dps.max);
}

/// The source damage of a damaging ailment from the range of its combined sources
/// (`Dmg Derivation`).
pub(in crate::calc) struct Derivation {
    /// Minimum and maximum source damage.
    pub range: (f64, f64),
    pub roll: f64,
    /// `DoT` multiplier and source damage of hits and of critical strikes.
    pub hit: (f64, f64),
    pub crit: (f64, f64),
    /// Whether the hits and the critical strikes have the same source damage.
    pub same: bool,
}

/// Words of a derivation.
pub(in crate::calc) struct DerivationWords {
    /// Such as `min source phys + (max source phys - min source phys) * average bleed roll`.
    pub sources: &'static str,
    /// Such as `Bleed`.
    pub name: &'static str,
    /// Decimal places of the damage of hits, when the critical strikes differ.
    pub hit_places: usize,
}

/// The lines of a derivation.
#[must_use]
pub(in crate::calc) fn derivation(words: &DerivationWords, steps: &Derivation) -> Vec<String> {
    let (min, max) = steps.range;
    let range = format!(
        "{} + ({} - {}) * {}%",
        f(min, 0),
        f(max, 0),
        f(min, 0),
        f(steps.roll, 2)
    );
    let sources = format!("^8{}", words.sources);
    let name = words.name;
    if steps.same {
        return vec![
            "Dmg Derivation:".to_owned(),
            range,
            sources,
            format!("* {} ^8({name} DoT Multi)", f(steps.hit.0, 2)),
            format!("= {}", f(steps.hit.1, 2)),
        ];
    }
    vec![
        "Non-Crit Dmg Derivation:".to_owned(),
        range.clone(),
        sources.clone(),
        format!("* {} ^8({name} DoT Multi for Non-Crit)", f(steps.hit.0, 2)),
        format!("= {}", f(steps.hit.1, words.hit_places)),
        String::new(),
        "Crit Dmg Derivation:".to_owned(),
        range,
        sources,
        format!("* {} ^8({name} DoT Multi for Crit)", f(steps.crit.0, 2)),
        format!("= {}", f(steps.crit.1, 2)),
    ]
}

/// The weighted `DoT` multiplier of hits and critical strikes (`breakdown.critDot`), when they
/// differ. `chances` are the chances in percent on a hit and on a critical strike, and
/// `crit_chances` the critical strike chances of the hits and of the ailments.
pub(in crate::calc) fn crit_dot(
    b: &mut Breakdowns,
    name: &str,
    (hit, crit): (f64, f64),
    chances: (f64, f64),
    crit_chances: (f64, f64),
) {
    if !ne(hit, crit) {
        return;
    }
    let from_hit = chances.0 / 100.0 * (1.0 - crit_chances.0 / 100.0);
    let from_crit = chances.1 / 100.0 * crit_chances.1 / 100.0;
    let total = from_hit + from_crit;
    let lines = pob_core::breakdown::crit_dot((hit, crit), (from_hit / total, from_crit / total));
    b.set(name, lines);
}

/// `breakdown[ailment.."Duration"]` of a damaging ailment.
pub(in crate::calc) fn damaging_duration(
    b: &mut Breakdowns,
    name: &str,
    duration: &ailment::DamagingDuration<'_>,
) {
    b.set(name, ailment::damaging_duration(duration));
}

/// `breakdown[ailment.."Damage"]`: the damage of one ailment of `ailment`, such as `poison`.
pub(in crate::calc) fn stack_damage(
    b: &mut Breakdowns,
    (name, ailment): (&str, &str),
    label: Option<&str>,
    (dps, duration): (f64, f64),
    damage: f64,
) {
    let mut lines: Vec<String> = label.map(|label| format!("{label}:")).into_iter().collect();
    lines.push(format!("{} ^8(damage per second)", f(dps, 1)));
    lines.push(format!("x {}s ^8({ailment} duration)", f(duration, 2)));
    lines.push(format!("= {} ^8damage per {ailment} stack", f(damage, 1)));
    b.set(name, lines);
}
