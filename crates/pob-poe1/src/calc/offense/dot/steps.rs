//! The values of the breakdowns that bleeding, poison, and ignite share
//! (`CalcOffence.lua:4462-5380`).

pub(super) use pob_core::breakdown::ailment::DamagingDuration;

use pob_core::breakdown::ailment::Application;
use pob_core::breakdown::lua_format::ne;
use pob_core::mod_db::{EvalConfig, ModStore};

use super::super::ailments::{HitState, traced_source_range};
use super::dot_resistance;
use crate::calc::breakdown::calcs::offense::ailments::{self as breakdown, AilmentDps, Derivation};
use crate::calc::breakdown::calcs::offense::damage::eff_mult;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;
use crate::calc::weapon::DAMAGE_TYPES;

/// The source damage of a damaging ailment from hits and from critical strikes.
pub(super) struct Sides {
    /// Chances in percent on a hit and on a critical strike.
    pub(super) chances: (f64, f64),
    /// Critical strike chance of the ailments.
    pub(super) crit_chance: f64,
    /// Average source damage with the `DoT` multiplier, range of the source damage, and `DoT`
    /// multiplier of hits and of critical strikes.
    pub(super) hit: (f64, (f64, f64), f64),
    pub(super) crit: (f64, (f64, f64), f64),
}

impl Sides {
    /// The application of the average source damage (`calcAilmentDamage`).
    pub(super) const fn application(&self) -> Application {
        Application {
            chances: self.chances,
            crit_chance: self.crit_chance,
            damage: (self.hit.0, self.crit.0),
            source_mult: 1.0,
        }
    }

    /// The lowest and the highest base damage of an ailment.
    fn range(&self) -> (f64, f64) {
        let ((min, max), multi) = (self.hit.1, self.hit.2);
        let low = Application {
            damage: (min * multi, 0.0),
            ..self.application()
        };
        let high = Application {
            crit_chance: 100.0,
            damage: (max * multi, self.crit.1.1 * self.crit.2),
            ..low
        };
        (low.base(), high.base())
    }

    /// The derivation of the average source damage from the range of the critical strikes.
    pub(super) fn derivation(&self, roll: f64, pass_crit_chance: f64) -> Derivation {
        let (hit, crit) = (self.hit, self.crit);
        Derivation {
            range: crit.1,
            roll,
            hit: (hit.2, hit.0),
            crit: (crit.2, crit.0),
            same: !ne(hit.0, crit.0) || pass_crit_chance == 0.0,
        }
    }

    /// `breakdown[ailment.."DotMulti"]` (`breakdown.critDot`). `crit_chance` is the critical
    /// strike chance of the hits.
    pub(super) fn crit_dot(
        &self,
        b: &mut pob_core::breakdown::Breakdowns,
        name: &str,
        crit_chance: f64,
    ) {
        let multis = (self.hit.2, self.crit.2);
        let crit_chances = (crit_chance, self.crit_chance);
        breakdown::crit_dot(b, name, multis, self.chances, crit_chances);
    }
}

/// The factors of the damage per second of a damaging ailment.
pub(super) struct DotScale {
    pub(super) name: &'static str,
    /// Base damage per second.
    pub(super) base: f64,
    /// Share of the source damage that an ailment deals per second, as a fraction.
    pub(super) percent: (f64, f64),
    pub(super) effect_mod: f64,
    pub(super) rate: (f64, &'static str),
    /// Number of active ailments, and its text when the breakdown shows it.
    pub(super) stacks: (f64, Option<&'static str>),
    pub(super) eff_mult: f64,
    /// Uncapped and capped damage per second.
    pub(super) dps: (f64, f64),
}

/// The steps of the damage per second of a damaging ailment.
pub(super) fn dps_steps(
    sides: &Sides,
    scale: &DotScale,
    state: &HitState<'_>,
    dot_dps_cap: f64,
) -> AilmentDps {
    let (low, high) = sides.range();
    let (mult, div) = scale.percent;
    let (stacks, stacks_text) = scale.stacks;
    let factors = |value: f64| value * scale.effect_mod * scale.rate.0 * stacks * scale.eff_mult;
    let low = factors(low * mult / div);
    let high = factors(high * mult / div * state.ailment_effect);
    AilmentDps {
        name: scale.name,
        base: scale.base,
        effect_mod: scale.effect_mod,
        rate: scale.rate,
        stacks: stacks_text.map(|text| (stacks, text)),
        eff_mult: scale.eff_mult,
        dps: scale.dps,
        min: (low, low.min(dot_dps_cap)),
        max: (high, high.min(dot_dps_cap)),
    }
}

/// `breakdown[ailment..<Type>]` of a pass: the source damage of each type of `sources`.
pub(super) fn source_tables(
    db: &dyn ModStore,
    (dot_cfg, sources): (&EvalConfig, &[(usize, u8)]),
    state: &HitState<'_>,
    ailment: &str,
    out: &mut Poe1CalcOutput,
) {
    let mut tables: [(Vec<String>, Vec<Vec<String>>); 5] = Default::default();
    for &(idx, extra) in sources {
        let (_, lines, rows) = traced_source_range(db, dot_cfg, state, idx, extra);
        tables[idx] = (lines, rows);
    }
    let Some(b) = out.breakdown() else {
        return;
    };
    for (kind, (lines, rows)) in DAMAGE_TYPES.iter().zip(tables) {
        breakdown::source_damage(b, &format!("{ailment}{kind}"), lines, rows);
    }
}

/// The effective DPS modifier of an ailment of `kind` against the enemy, and the duration of the
/// ailment.
pub(super) struct SkillSteps<'a> {
    /// Name of the ailment, such as `Bleed`.
    pub(super) ailment: &'a str,
    pub(super) kind: &'a str,
    /// Whether the enemy resistance shows its source.
    pub(super) source: bool,
    pub(super) eff_mult: f64,
    pub(super) duration: DamagingDuration<'a>,
    /// The duration that the breakdown of the duration does not show.
    pub(super) usual_duration: f64,
}

/// `breakdown[ailment.."EffMult"]` and `breakdown[ailment.."Duration"]` of the skill.
pub(super) fn skill_steps(
    env: &Env<'_>,
    dot_cfg: &EvalConfig,
    steps: &SkillSteps<'_>,
    out: &mut Poe1CalcOutput,
) {
    let resistance = (env.mode.effective() && ne(steps.eff_mult, 1.0))
        .then(|| dot_resistance(env, dot_cfg, dot_cfg, steps.kind));
    let Some(b) = out.skill_breakdown() else {
        return;
    };
    if let Some(mut res) = resistance {
        if !steps.source {
            res.source = None;
        }
        b.set(
            format!("{}EffMult", steps.ailment),
            eff_mult(steps.kind, &res),
        );
    }
    if ne(steps.duration.total, steps.usual_duration) {
        let name = format!("{}Duration", steps.ailment);
        breakdown::damaging_duration(b, &name, &steps.duration);
    }
}
