//! Bleed, Poison, and Ignite (`calcDamagingAilmentOutputs`, `CalcOffence.lua:5541-5868`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::ailment::{Application, DotMitigation, dot_eff_mult, duration_lines};
use pob_core::breakdown::lua_format::{d, f, g, ne};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::{AilmentPass, AilmentSkill, application};
use crate::calc::damage::TYPES;
use crate::calc::offense::{DamagingAilmentOut, enemy_dot_parts};

/// `colorCodes.CUSTOM`.
const CUSTOM: &str = "^x5CF0BB";
/// `colorCodes.NEGATIVE`.
const NEGATIVE: &str = "^xDD0022";

/// The breakdowns of a damaging ailment of one pass.
pub(in crate::calc) fn damaging(
    b: &mut Breakdowns,
    skill: &AilmentSkill<'_>,
    pass: &AilmentPass<'_>,
    ailment: &str,
    out: &DamagingAilmentOut,
) {
    let parts = &out.parts;
    if !(ailment == "Poison" && skill.gas_cloud_poison) {
        b.set(
            format!("{ailment}StackPotential"),
            stack_potential(skill, pass, ailment, out),
        );
    }
    b.set(
        format!("{ailment}RollAverage"),
        roll_average(parts.stacks, out.stacks_max, out.roll_average),
    );
    let (hit_min, hit_max, crit_min, crit_max) = parts.source;
    let roll = out.roll_average / 100.0;
    let hit_avg = hit_min + (hit_max - hit_min) * roll;
    let crit_avg = crit_min + (crit_max - crit_min) * roll;
    let derivation = derivation(
        (hit_min, hit_max, crit_min, crit_max),
        out.roll_average,
        (hit_avg, crit_avg),
        pass.hand.crit_chance,
    );
    b.set(format!("{ailment}DPS"), derivation);
    let chances = (out.chance_on_hit, out.chance_on_crit);
    let app = Application {
        chances,
        crit_chance: parts.ailment_crit,
        damage: (hit_avg, crit_avg),
        source_mult: parts.source_mult,
    };
    application(b, pass, ailment, &app);
    let percent_base = parts.percent * out.magnitude_effect;
    let base = app.base() * percent_base;
    if base <= 0.0 {
        return;
    }
    if skill.enemy.mitigates && ne(out.eff_mult, 1.0) {
        b.set(
            format!("{ailment}EffMult"),
            eff_mult(skill, &out.dot_cfg, parts.damage_type, out.eff_mult),
        );
    }
    let cap = skill.env.misc.dot_dps_cap;
    if parts.ground_mult > 0.0 {
        ground(b, ailment, out, base, cap);
    }
    let scale =
        |base: f64| base * out.effect_mod * out.rate_mod * out.applied_stacks * out.eff_mult;
    let min_app = Application {
        damage: (hit_min, 0.0),
        ..app
    };
    let max_app = Application {
        crit_chance: 100.0,
        damage: (hit_max, crit_max),
        ..app
    };
    let uncapped = [
        scale(base),
        scale(min_app.base() * percent_base),
        scale(max_app.base() * percent_base),
    ];
    let dps = uncapped[0].min(cap);
    let rest = DpsLines {
        ailment,
        percent: parts.percent,
        magnitude: out.magnitude_effect,
        base,
        out,
        uncapped,
        cap,
    };
    b.entry(pass.name(&format!("{ailment}DPS")))
        .lines
        .extend(rest.lines());
    stacks_and_duration(b, skill, pass, ailment, out, (base, dps));
}

/// `globalBreakdown.BurningGroundDPS` or `globalBreakdown.CausticGroundDPS`.
fn ground(b: &mut Breakdowns, ailment: &str, out: &DamagingAilmentOut, base: f64, cap: f64) {
    let (name, kind) = if ailment == "Ignite" {
        ("BurningGroundDPS", ("ignite", "Burning"))
    } else {
        ("CausticGroundDPS", ("single poison", "Caustic"))
    };
    let unit = base * out.effect_mod * out.rate_mod;
    let mult = out.parts.ground_mult;
    let total = (unit * out.eff_mult * mult / 100.0).min(cap);
    b.set(
        name,
        vec![
            format!("{} ^8({} damage per second)", f(unit, 1), kind.0),
            format!("* {}% ^8(percent as {} ground)", f(mult, 1), kind.1),
            format!("* {} ^8(effective DPS modifier)", f(out.eff_mult, 3)),
            format!("= {} ^8per second", f(total, 1)),
        ],
    );
}

/// `breakdown[ailment.."Damage"]` of a stacking ailment and `globalBreakdown[ailment.."Duration"]`.
fn stacks_and_duration(
    b: &mut Breakdowns,
    skill: &AilmentSkill<'_>,
    pass: &AilmentPass<'_>,
    ailment: &str,
    out: &DamagingAilmentOut,
    (base, dps): (f64, f64),
) {
    if out.can_stack {
        let mut lines = pass.label_lines();
        lines.extend([
            format!("{} ^8(DPS of all stacks)", f(base, 1)),
            format!("x {}s ^8(ailment duration)", f(out.duration, 2)),
            format!(
                "= {} ^8total damage of all stacks",
                f(dps * out.duration, 1)
            ),
        ]);
        b.set(pass.name(&format!("{ailment}Damage")), lines);
    }
    let (base_duration, duration_mod) = out.parts.duration;
    if ne(out.duration, base_duration) {
        let mult = skill.debuff_duration_mult;
        let factors = [
            (
                format!("x {} ^8(duration modifier)", f(duration_mod, 2)),
                duration_mod,
            ),
            (
                format!("/ {} ^8(burn rate modifier)", f(out.rate_mod, 2)),
                out.rate_mod,
            ),
            (
                format!("/ {} ^8(debuff expires slower/faster)", f(1.0 / mult, 2)),
                mult,
            ),
        ];
        b.set(
            format!("{ailment}Duration"),
            duration_lines(base_duration, &factors, out.duration),
        );
    }
}

/// `globalBreakdown[ailment.."StackPotential"]`.
fn stack_potential(
    skill: &AilmentSkill<'_>,
    pass: &AilmentPass<'_>,
    ailment: &str,
    out: &DamagingAilmentOut,
) -> Vec<String> {
    let hand = pass.hand;
    let mut lines = vec![
        format!(
            "{CUSTOM}The percentage of your max stacks that are applied on average if you are \
             attacking constantly"
        ),
        String::new(),
    ];
    let config = skill.env.enemy_db.sum(
        ModType::Base,
        &[&format!("Multiplier:{ailment}Stacks")],
        &EvalConfig::default(),
    );
    if config > 0.0 {
        lines.push(format!(
            "{} ^8(ailment stacks config override)",
            f(config, 2)
        ));
    } else {
        lines.push(format!(
            "{} ^8(chance to hit)",
            f(hand.hit_chance / 100.0, 2)
        ));
        lines.push(format!(
            "* {} ^8(chance to apply)",
            f(out.chance_per_hit / 100.0, 2)
        ));
        let time = hand.hit_time_override.unwrap_or(hand.hit_time);
        if skill.triggered_on_death {
            lines.push("* 1 ^8Cast on Death override".to_owned());
        } else if let Some(cooldown) = hand.cooldown {
            lines.push(format!(
                "* ({} / max({}, {}) ^8(Duration / max(Cooldown, Cast Time))",
                f(out.duration, 2),
                f(cooldown, 2),
                f(time, 2)
            ));
        } else if skill.speed > 0.0 {
            lines.push(format!(
                "* ({} / {}) ^8(Duration / Attack Time)",
                f(out.duration, 2),
                f(skill.hit_time.unwrap_or(hand.hit_time), 2)
            ));
        }
        if ne(hand.dps_multiplier, 1.0) {
            lines.push(format!(
                "* {} ^8(DPS multiplier for this skill)",
                g(hand.dps_multiplier)
            ));
        }
    }
    lines.push(format!("/ {} ^8(max number of stacks)", d(out.stacks_max)));
    lines.push(format!("= {}", f(out.stack_potential, 2)));
    lines
}

/// `globalBreakdown[ailment.."RollAverage"]`.
pub(super) fn roll_average(stacks: f64, max_stacks: f64, roll: f64) -> Vec<String> {
    let mut lines = vec![
        format!(
            "{CUSTOM}This is the average roll of an ailment affecting the enemy if you are \
             constantly attacking"
        ),
        format!("{CUSTOM}Uses a weighted average formula when stack potential is over 100%"),
        format!(
            "{CUSTOM}If hitting constantly, your average strongest ailment currently achieves \
             ^7{}%{CUSTOM} of its max damage",
            f(roll, 2)
        ),
        String::new(),
        "Average Roll:".to_owned(),
    ];
    if stacks >= max_stacks {
        lines.extend([
            format!("{} - ({} - 1)/2", f(stacks, 2), f(max_stacks, 2)),
            format!("/ ({} + 1)", f(stacks, 2)),
            format!("= {}%", f(roll, 2)),
        ]);
    } else {
        lines.push(format!("50% (averaging <= {} applications)", d(max_stacks)));
    }
    lines
}

/// `globalBreakdown[ailment.."DPS"]`: the average damage of the rolls of hits and critical hits.
fn derivation(
    (hit_min, hit_max, crit_min, crit_max): (f64, f64, f64, f64),
    roll: f64,
    (hit_avg, crit_avg): (f64, f64),
    crit_chance: f64,
) -> Vec<String> {
    let mut lines = vec!["Non-Crit Dmg Derivation:".to_owned()];
    lines.extend(derivation_lines((hit_min, hit_max), roll, hit_avg));
    if ne(hit_avg, crit_avg) || crit_chance > 0.0 {
        lines.extend([String::new(), "Crit Dmg Derivation:".to_owned()]);
        lines.extend(derivation_lines((crit_min, crit_max), roll, crit_avg));
    }
    lines
}

/// The lines of the average damage of the roll between the least and the most damage.
fn derivation_lines((min, max): (f64, f64), roll: f64, avg: f64) -> [String; 3] {
    [
        format!(
            "{} + ({} - {}) * {}%",
            f(min, 0),
            f(max, 0),
            f(min, 0),
            f(roll, 2)
        ),
        "^8min combined sources + (max combined sources - min combined sources) * average roll"
            .to_owned(),
        format!("= {}", f(avg, 2)),
    ]
}

/// `globalBreakdown[ailment.."EffMult"]`.
fn eff_mult(skill: &AilmentSkill<'_>, cfg: &EvalConfig, index: usize, mult: f64) -> Vec<String> {
    let (resist, taken_inc, taken_more) = enemy_dot_parts(skill.enemy, cfg, index);
    let source = skill.enemy.resists_of_player[index]
        .is_some()
        .then(|| format!("Your {} Resistance", TYPES[index]));
    dot_eff_mult(&DotMitigation {
        physical: index == 0,
        resist,
        taken_inc,
        taken_more,
        mult,
        source: source.as_deref(),
    })
}

/// The lines of `breakdown[ailment.."DPS"]` after its source damage.
struct DpsLines<'a> {
    ailment: &'a str,
    /// `data.misc[ailment.."PercentBase"]`.
    percent: f64,
    /// `<Ailment>MagnitudeEffect`.
    magnitude: f64,
    /// Base damage per second (`baseVal`).
    base: f64,
    out: &'a DamagingAilmentOut,
    /// Damage per second before the cap: the average, the least, and the most.
    uncapped: [f64; 3],
    /// `data.misc.DotDpsCap`.
    cap: f64,
}

impl DpsLines<'_> {
    fn lines(&self) -> Vec<String> {
        let out = self.out;
        let [avg, min, max] = self.uncapped;
        let [dps, min_capped, max_capped] = self.uncapped.map(|value| value.min(self.cap));
        let mut lines = vec![
            format!(
                "x {} ^8(ailment deals {}% per second)",
                f(self.percent, 2),
                d(self.percent * 100.0)
            ),
            format!("x {} ^8(ailment magnitude effect)", f(self.magnitude, 2)),
            format!("= {}", f(self.base, 1)),
            String::new(),
            format!("Average DPS for all {}s:", self.ailment),
        ];
        if ne(self.base, avg) {
            lines.push(format!("{} ^8(base damage per second)", f(self.base, 1)));
        }
        let factors = [
            (out.effect_mod, 2, "ailment effect modifier"),
            (out.rate_mod, 2, "rate modifier"),
            (out.applied_stacks, 2, "avg ailment stacks"),
            (out.eff_mult, 3, "effective DPS modifier from enemy debuffs"),
        ];
        for (value, places, text) in factors {
            if ne(value, 1.0) {
                lines.push(format!("x {} ^8({text})", f(value, places)));
            }
        }
        if ne(dps, avg) {
            lines.push(format!("= {} ^8(Uncapped raw ailment DPS)", f(avg, 1)));
            lines.push(overcapped("", avg, dps));
            lines.push(format!("= {} ^8(Capped ailment DPS)", d(dps)));
        } else {
            lines.push(format!("= {} ^8per second", f(dps, 1)));
        }
        lines.push(format!(
            "{}% of Maximum ailment DPS",
            f(dps / max_capped * 100.0, 2)
        ));
        lines.extend([String::new(), "DPS Range:".to_owned()]);
        let capped = ne(max_capped, max) || ne(min_capped, min);
        lines.push(format!(
            "{} to {} ^8({}ailment DPS Range)",
            f(min, 0),
            f(max, 0),
            if capped { "Uncapped " } else { "" }
        ));
        if ne(min_capped, min) {
            lines.push(overcapped("Min ", min, min_capped));
        }
        if ne(max_capped, max) {
            lines.push(overcapped("Max ", max, max_capped));
        }
        if capped {
            lines.push(format!(
                "{} to {} ^8(Capped ailment DPS Range)",
                f(min_capped, 0),
                f(max_capped, 0)
            ));
        }
        lines
    }
}

/// The line of damage per second over the cap.
fn overcapped(kind: &str, uncapped: f64, capped: f64) -> String {
    format!(
        "^8(Raw {kind}ailment DPS is {NEGATIVE}overcapped ^8by^7 {} ^8:^7 {}%^8)",
        f(uncapped - capped, 0),
        f((uncapped - capped) / capped * 100.0, 1)
    )
}

/// The values of a damaging ailment of one hand that `combineStat` uses.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct HandAilment {
    /// `<Ailment>DPS` of the hand.
    pub dps: f64,
    /// `<Ailment>Chance` of the hand.
    pub chance: f64,
    /// `HitChance` of the hand.
    pub hit_chance: f64,
    /// `<Ailment>Damage` of the hand, when the ailment stacks.
    pub damage: Option<f64>,
}

/// `combineStat(ailment.."DPS", "CHANCE_AILMENT", ...)` and `combineStat(ailment.."Damage",
/// "CHANCE", ...)` of an attack with both weapons (`CalcOffence.lua:2770-2823`).
pub(in crate::calc) fn combine_hands(
    b: &mut Breakdowns,
    ailment: &str,
    (main, off): (&HandAilment, &HandAilment),
    stacks_max: f64,
) {
    let main_chance = main.chance * main.hit_chance;
    let off_chance = off.chance * off.hit_chance;
    let main_portion = main_chance / (main_chance + off_chance);
    let off_portion = off_chance / (main_chance + off_chance);
    let (high, low) = (main.dps.max(off.dps), main.dps.min(off.dps));
    let max_stacks = (1.0 / stacks_max).min(1.0);
    let total = high * max_stacks + low * (1.0 - max_stacks);
    let mut lines = vec![
        String::new(),
        format!(
            "{}% of ailment stacks use maximum damage",
            f(max_stacks * 100.0, 2)
        ),
        format!(
            "Max Damage comes from {}",
            if main.dps >= off.dps {
                "Main Hand"
            } else {
                "Off Hand"
            }
        ),
        format!("= {}", f(high * max_stacks, 1)),
    ];
    if max_stacks < 1.0 {
        lines.push(format!(
            "{}% of ailment stacks use non-maximum damage",
            f((1.0 - max_stacks) * 100.0, 2)
        ));
        lines.push(format!("= {}", f(low * (1.0 - max_stacks), 1)));
    }
    lines.extend([String::new(), "Total:".to_owned()]);
    if max_stacks < 1.0 {
        lines.push(format!(
            "{} + {}",
            f(high * max_stacks, 1),
            f(low * (1.0 - max_stacks), 1)
        ));
    }
    lines.push(format!("= {}", f(total, 1)));
    b.entry(format!("{ailment}DPS")).lines.extend(lines);
    if let (Some(main_damage), Some(off_damage)) = (main.damage, off.damage) {
        let (main_part, off_part) = (main_damage * main_portion, off_damage * off_portion);
        b.entry(format!("{ailment}Damage")).lines.extend([
            "Contribution from Main Hand:".to_owned(),
            f(main_damage, 1),
            format!(
                "x {} ^8(portion of instances created by main hand)",
                f(main_portion, 3)
            ),
            format!("= {}", f(main_part, 1)),
            "Contribution from Off Hand:".to_owned(),
            f(off_damage, 1),
            format!(
                "x {} ^8(portion of instances created by off hand)",
                f(off_portion, 3)
            ),
            format!("= {}", f(off_part, 1)),
            "Total:".to_owned(),
            format!("{} + {}", f(main_part, 1), f(off_part, 1)),
            format!("= {}", f(main_part + off_part, 1)),
        ]);
    }
}
