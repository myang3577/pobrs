//! Shock and Chill (`CalcOffence.lua:6028-6163`).

use pob_core::breakdown::ailment::{Application, EffectTable, duration_lines, effect_table};
use pob_core::breakdown::lua_format::{d, f, ne};
use pob_core::breakdown::{BreakdownTable, Breakdowns, MultiChain};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::{AilmentPass, AilmentSkill, application};
use pob_data_gen::constants::Poe2GameConstants;

use crate::calc::config::boss_tier;
use crate::calc::offense::NonDamagingParts;

/// The rules of the effect of a non-damaging ailment (`nonDamagingAilmentsConfig` and
/// `data.nonDamagingAilment`).
pub(super) struct Rules {
    pub name: &'static str,
    /// The effects that the table always shows.
    pub effects: &'static [f64],
    /// Least effect.
    pub min: f64,
    /// Base duration.
    pub duration: f64,
    /// Effect without modifiers when the hit deals as much damage as the ailment threshold.
    pub scale: f64,
    /// Whether the effect grows with the effect on the enemy (`ramping`).
    pub ramping: bool,
}

impl Rules {
    /// The rules of Shock.
    pub(super) fn shock(constants: &Poe2GameConstants) -> Self {
        Self {
            name: "Shock",
            effects: &[10.0, 20.0, 40.0],
            min: constants.base_shock_magnitude,
            duration: constants.base_shock_duration,
            scale: 50.0,
            ramping: true,
        }
    }

    /// The rules of Chill.
    pub(super) fn chill(constants: &Poe2GameConstants) -> Self {
        Self {
            name: "Chill",
            effects: &[10.0, 20.0],
            min: 30.0,
            duration: constants.base_chill_duration,
            scale: constants.chill_effect_multiplier,
            ramping: false,
        }
    }

    /// The effect of a hit that deals `damage` (`effect`).
    fn effect(&self, damage: f64, threshold: f64, effect_mod: f64) -> f64 {
        if self.ramping {
            self.scale * (damage / threshold).powf(0.4) * effect_mod
        } else {
            self.scale * (damage / threshold) * effect_mod
        }
    }

    /// The ailment threshold at which `damage` makes the effect `value` (`thresh`).
    fn threshold(&self, damage: f64, value: f64, effect_mod: f64) -> f64 {
        if self.ramping {
            damage * (self.scale * effect_mod / value).powf(2.5)
        } else {
            damage * (self.scale * effect_mod / value)
        }
    }
}

/// The breakdowns of Shock or Chill of one pass.
pub(in crate::calc) fn non_damaging(
    b: &mut Breakdowns,
    skill: &AilmentSkill<'_>,
    pass: &AilmentPass<'_>,
    ailment: &str,
    parts: &NonDamagingParts,
) {
    let constants = &skill.env.game_constants;
    let (rules, (maximum, current)) = if ailment == "Shock" {
        let max = skill.shock.0.unwrap_or(100.0);
        (Rules::shock(constants), (max, skill.shock.1))
    } else {
        let max = skill.chill.0.unwrap_or(constants.chill_max_effect);
        (Rules::chill(constants), (max, skill.chill.1))
    };
    let mut effect_lines = vec![pob_core::breakdown::ailment::mode_line(skill.crits_only)];
    let app = Application {
        chances: parts.chances,
        crit_chance: parts.crit_chance,
        damage: parts.source,
        source_mult: parts.source_mult,
    };
    let dps = pass.name(&format!("{ailment}DPS"));
    application(b, pass, ailment, &app);
    let damage = app.base() * parts.source_mult;
    let (hit, crit) = parts.magnitudes;
    if damage > 0.0 && ne(hit, crit) {
        let magnitude = |value, source: &str| format!("x {} ^8({source})", f(value, 2));
        let average = Application {
            damage: parts.magnitudes,
            ..app
        }
        .base();
        effect_lines.extend([
            magnitude(hit, "magnitude from non-crits"),
            magnitude(crit, "magnitude from crits"),
            format!(
                "= {}",
                magnitude(average, &format!("average per {ailment} inflicted"))
            ),
        ]);
    }
    b.set(format!("{ailment}EffectMod"), effect_lines);
    if damage <= 0.0 {
        return;
    }
    let current = current.min(maximum).max(0.0);
    let desired = skill
        .env
        .enemy_db
        .sum(
            ModType::Base,
            &[&format!("Desired{ailment}Val")],
            &EvalConfig::default(),
        )
        .min(maximum)
        .max(0.0);
    let effect = Effect {
        rules: &rules,
        damage,
        modifier: parts.effect_mod,
        threshold: skill.threshold,
        values: (current, desired, maximum),
        boss: boss_tier(skill.env),
    };
    b.entry(dps).tables.push(effect.table());
    let (inc, more, duration) = parts.duration;
    if ne(duration, rules.duration) {
        let mult = skill.debuff_duration_mult;
        let factors = [
            (
                format!(
                    "x {} ^8(increased/reduced duration)",
                    f(1.0 + inc / 100.0, 2)
                ),
                1.0 + inc / 100.0,
            ),
            (format!("x {} ^8(more/less duration)", f(more, 2)), more),
            (
                format!("/ {} ^8(debuff expires slower/faster)", f(1.0 / mult, 2)),
                mult,
            ),
        ];
        let mut lines = pass.label_lines();
        lines.extend(duration_lines(rules.duration, &factors, duration));
        b.set(pass.name(&format!("{ailment}Duration")), lines);
    }
}

/// The table of the effect of a non-damaging ailment at some ailment thresholds.
pub(super) struct Effect<'a> {
    pub rules: &'a Rules,
    /// Source damage of the ailment.
    pub damage: f64,
    /// Effect modifier of the ailment.
    pub modifier: f64,
    /// Ailment threshold of the enemy.
    pub threshold: f64,
    /// Current, desired, and most effect on the enemy.
    pub values: (f64, f64, f64),
    /// Label of the enemy (`enemyIsBoss`).
    pub boss: &'a str,
}

impl Effect<'_> {
    pub(super) fn table(&self) -> BreakdownTable {
        let rules = self.rules;
        let (current, desired, maximum) = self.values;
        let thresh = |value: f64| rules.threshold(self.damage, value, self.modifier);
        let enemy_effect = if self.threshold > 0.0 {
            rules.effect(self.damage, self.threshold, self.modifier)
        } else {
            0.0
        };
        effect_table(&EffectTable {
            ailment: rules.name,
            effects: rules.effects,
            limits: [rules.min, maximum, current, desired],
            precision: 0,
            ramping: rules.ramping,
            threshold: (self.threshold, self.boss),
            enemy_effect,
            thresh: &thresh,
            footer: None,
        })
    }
}

/// `breakdown.DotChill` of a skill that chills without hits (`CalcOffence.lua:6043-6060`).
pub(in crate::calc) fn chilling_area(
    b: &mut Breakdowns,
    pass: &AilmentPass<'_>,
    ((inc, more), cap): ((f64, f64), f64),
) {
    let mut lines = Vec::new();
    let increased = 1.0 + inc / 100.0;
    let effect = cap.min((30.0 * increased * more).floor());
    MultiChain::new(Some(("30% ^8(base)".to_owned(), 30.0)))
        .label(&format!("Effect of Chill: ^8(capped at {}%)", d(cap)))
        .factor(
            format!("{} ^8(increased/reduced effect of chill)", f(increased, 2)),
            increased,
        )
        .factor(
            format!("{} ^8(more/less effect of chill)", f(more, 2)),
            more,
        )
        .total(format!("= {}%", f(effect, 0)))
        .write(&mut lines);
    b.set(pass.name("DotChill"), lines);
}
