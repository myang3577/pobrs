//! Shock and Chill (`CalcOffence.lua:6028-6163`).

use pob_core::breakdown::ailment::{AilmentApplication, duration_lines};
use pob_core::breakdown::lua_format::{d, f, ne, num};
use pob_core::breakdown::{BreakdownTable, Breakdowns, MultiChain};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::{AilmentPass, AilmentSkill, application, mode_line};
use pob_data_gen::constants::Poe2GameConstants;

use crate::calc::config::boss_tier;
use crate::calc::offence::NonDamagingParts;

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
    b.set(
        format!("{ailment}EffectMod"),
        vec![mode_line(skill.crits_only)],
    );
    let app = AilmentApplication {
        chances: parts.chances,
        crit_chance: pass.hand.crit_chance,
        damage: parts.source,
        source_mult: parts.source_mult,
    };
    let dps = pass.name(&format!("{ailment}DPS"));
    application(b, pass, ailment, &app);
    let damage = app.base() * parts.source_mult;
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
        let mut effects = rules.effects.to_vec();
        if rules.min != 0.0 {
            effects.push(rules.min);
        }
        if self.threshold > 0.0 {
            effects.push(rules.effect(self.damage, self.threshold, self.modifier));
        }
        let has = |list: &[f64], value: f64| list.iter().any(|item| !ne(*item, value));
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
        let ramping = current > 0.0 && rules.ramping;
        let mut table =
            BreakdownTable::new(&["Ailment Threshold", &format!("{} Effect", rules.name)]);
        table.label = Some(format!(
            "Resulting ailment effect{}",
            if ramping {
                format!(
                    " ^8(with a ^7{}% ^8{} on the enemy)^7",
                    num(current),
                    rules.name
                )
            } else {
                String::new()
            }
        ));
        for raw in effects {
            let thresh = rules.threshold(self.damage, raw, self.modifier);
            let whole = !ne(raw / raw.floor(), 1.0);
            let value = raw.floor();
            let mut labels = Vec::new();
            if whole && value != 0.0 {
                let named = [
                    (current, "current"),
                    (desired, "desired"),
                    (maximum, "maximum"),
                    (rules.min, "minimum"),
                ];
                labels.extend(
                    named
                        .iter()
                        .filter(|(v, _)| !ne(value, *v))
                        .map(|(_, l)| *l),
                );
            }
            let boss = !ne((thresh + 0.5).floor(), (self.threshold + 0.5).floor());
            table.rows.push(vec![
                format!(
                    "{}{}",
                    d(thresh),
                    if boss {
                        format!(" ^8({})", self.boss)
                    } else {
                        String::new()
                    }
                ),
                format!(
                    "{}%{}",
                    f(value, 0),
                    if labels.is_empty() {
                        String::new()
                    } else {
                        format!(" ^8({})", labels.join(", "))
                    }
                ),
            ]);
        }
        table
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
