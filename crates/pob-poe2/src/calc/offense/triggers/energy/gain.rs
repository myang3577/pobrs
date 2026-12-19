//! The Energy that meta gems gain from each kind of event.

use pob_core::breakdown::lua_format::{d, f};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::freeze::{FreezePenalty, freeze_rate};
use super::super::sources::{Source, SourceKind, SourceRule};
use super::super::{SkillKey, TriggerContext};
use super::{EPSILON, EnergyGain, EnergySource, MetaGem, round_energy};

/// Power of a unique enemy, which upstream assumes without a `monsterPower` input.
const UNIQUE_MONSTER_POWER: f64 = 20.0;
/// Base distance in meters and base time in seconds of a dodge roll.
const DODGE_ROLL: (f64, f64) = (4.6, 1.0);

impl TriggerContext<'_> {
    /// Energy gain of a meta gem, and whether a skill causes it. `None` when nothing can.
    pub(super) fn energy_gain(
        &self,
        meta: &MetaGem<'_>,
        waiting: &[SkillKey],
    ) -> Option<(EnergyGain, bool)> {
        let energy_mult = meta.skill.factor("EnergyGenerated");
        let own = |gain: EnergyGain| {
            let per_event = round_energy(gain.per_event, energy_mult);
            Some((EnergyGain { per_event, ..gain }, false))
        };
        match meta.source {
            EnergySource::Blocks => own(self.block_energy(meta)),
            EnergySource::DodgeRolls => own(self.dodge_roll_energy(meta)),
            EnergySource::CharmCharges => own(EnergyGain::new(
                meta.skill.data("energyPerCharmCharge"),
                self.env
                    .config
                    .number("multiplierCharmChargesUsedPerSecond")
                    .unwrap_or(0.0),
            )),
            EnergySource::Hits { .. } | EnergySource::Ailments => self
                .best_hit_energy(meta, energy_mult, waiting)
                .map(|gain| (gain, true)),
        }
    }

    /// Energy of the skill whose hits trigger the meta gem most often.
    fn best_hit_energy(
        &self,
        meta: &MetaGem<'_>,
        energy_mult: f64,
        waiting: &[SkillKey],
    ) -> Option<EnergyGain> {
        let rule = SourceRule {
            kind: match meta.source {
                EnergySource::Hits { kind, .. } => kind,
                _ => SourceKind::Any,
            },
            needs_hit: true,
            allow_fake_hit: matches!(meta.source, EnergySource::Ailments),
            allow_triggered: false,
        };
        let max_energy = meta.energy_per_trigger();
        let mut best: Option<(EnergyGain, f64)> = None;
        for source in self.sources(rule, waiting) {
            let source_mult = source
                .skill
                .db
                .more(&["EnergyGeneratedFromSkill"], &source.skill.cfg);
            let mult = source_mult * energy_mult;
            // An Invocation cannot gain more Energy than it can store.
            let max_award = meta
                .capacity()
                .filter(|_| mult > 0.0)
                .map_or(f64::INFINITY, |capacity| capacity / mult);
            let Some(gain) = self.source_energy(meta, &source, max_award) else {
                continue;
            };
            let per_event = round_energy(gain.per_event, mult);
            let trigger_rate = if per_event > 0.0 {
                gain.events_per_second / (max_energy / per_event - EPSILON).ceil()
            } else {
                0.0
            };
            // A source that never triggers is still a source.
            if best.as_ref().is_none_or(|(_, rate)| trigger_rate > *rate) {
                let source = Some(source.main.skill.name.clone());
                let gain = EnergyGain {
                    per_event,
                    source,
                    source_mult,
                    ..gain
                };
                best = Some((gain, trigger_rate));
            }
        }
        best.map(|(gain, _)| gain)
    }

    /// Energy of the hits of one skill. Harder hits generate more, up to the Monster Power.
    fn source_energy(
        &self,
        meta: &MetaGem<'_>,
        source: &Source<'_>,
        max_award: f64,
    ) -> Option<EnergyGain> {
        let EnergySource::Hits {
            energy_key,
            on_crit,
            ..
        } = meta.source
        else {
            return self.ailment_energy(meta, source, max_award);
        };
        let hits = &source.hits;
        // The critical hit chance already includes the hit chance.
        let (damage, chance) = if on_crit {
            (hits.crit_damage, hits.crit_chance)
        } else {
            (hits.average_damage, hits.hit_chance)
        };
        let power = self.monster_power();
        let threshold = source.out.number("EnemyAilmentThreshold")?;
        Some(EnergyGain::new(
            (meta.skill.data(energy_key) * power * damage / threshold)
                .min(power)
                .min(max_award),
            hits.rate() * hits.dps_multiplier * chance / 100.0,
        ))
    }

    /// Average Energy of the elemental Ailments that the hits of one skill inflict.
    fn ailment_energy(
        &self,
        meta: &MetaGem<'_>,
        source: &Source<'_>,
        max_award: f64,
    ) -> Option<EnergyGain> {
        let (hits, env) = (&source.hits, self.env);
        let out = |name: &str| source.out.number(name).unwrap_or(0.0);
        let hit_rate = hits.rate() * hits.dps_multiplier * hits.hit_chance / 100.0;
        if hit_rate <= 0.0 {
            return None;
        }
        let power = self.monster_power();
        let buildup = out("FreezeBuildupAvg");
        let duration_mod = source.out.number("FreezeDurationMod").unwrap_or(1.0);
        let frozen_time = env.game_constants.freeze_duration * duration_mod;
        let freezes = if buildup > 0.0 {
            let penalty = FreezePenalty {
                threshold: env.game_constants.freeze_threshold_modifier / 100.0,
                duration: env.game_constants.freeze_modifier_duration,
            };
            freeze_rate(hit_rate, buildup, frozen_time, penalty)
        } else {
            0.0
        };
        let threshold = source.out.number("EnemyAilmentThreshold")?;
        let ignite_energy =
            meta.skill.data("energyPerPowerOnIgnite") * power * out("IgniteUnmitigatedDamage")
                / threshold;
        let ailments = [
            (
                hit_rate * out("ShockChance") / 100.0,
                meta.skill.data("energyPerPowerOnShock") * power,
            ),
            (
                hit_rate * out("IgniteChancePerHit") / 100.0,
                ignite_energy.min(power),
            ),
            (freezes, meta.skill.data("energyPerPowerOnFreeze") * power),
        ];
        let rate: f64 = ailments.iter().map(|(rate, _)| rate).sum();
        let energy: f64 = ailments
            .iter()
            .map(|(rate, energy)| rate * energy.min(max_award))
            .sum();
        if rate <= 0.0 {
            return None;
        }
        let mut gain = EnergyGain::new(energy / rate, rate);
        if self.defense.breakdowns.is_some() {
            let [shock, ignite, freeze] =
                ailments.map(|(rate, energy)| (rate, energy.min(max_award)));
            let capped = ailments.iter().any(|(_, energy)| *energy > max_award);
            gain.lines = ailment_lines(
                [shock, ignite, freeze],
                (frozen_time, env),
                meta,
                max_award,
                capped,
            );
        }
        Some(gain)
    }

    /// Monster Power of the enemy.
    fn monster_power(&self) -> f64 {
        self.env
            .config
            .number("monsterPower")
            .filter(|power| *power > 0.0)
            .unwrap_or(UNIQUE_MONSTER_POWER)
    }

    /// Energy of the hits that the player blocks. Evaded and dodged hits cannot be blocked.
    fn block_energy(&self, meta: &MetaGem<'_>) -> EnergyGain {
        /// Outputs for avoiding each kind of hit: evade, dodge, and block chance.
        const HIT_TYPES: [(&str, &str, &str, &str); 4] = [
            (
                "Melee",
                "MeleeEvadeChance",
                "EffectiveAttackDodgeChance",
                "EffectiveBlockChance",
            ),
            (
                "Projectile",
                "ProjectileEvadeChance",
                "EffectiveAttackDodgeChance",
                "EffectiveProjectileBlockChance",
            ),
            (
                "Spell",
                "SpellEvadeChance",
                "EffectiveSpellDodgeChance",
                "EffectiveSpellBlockChance",
            ),
            (
                "SpellProjectile",
                "SpellProjectileEvadeChance",
                "EffectiveSpellDodgeChance",
                "EffectiveSpellProjectileBlockChance",
            ),
        ];
        let chance = |name: &str| self.defense.number(name).unwrap_or(0.0) / 100.0;
        let blocked = |(_, evade, dodge, block): &(&str, &str, &str, &str)| {
            (1.0 - chance(evade)) * (1.0 - chance(dodge)) * chance(block)
        };
        let category = self.env.config.text("enemyDamageType").unwrap_or("Average");
        let block_chance = match category {
            "Average" => HIT_TYPES.iter().map(blocked).sum::<f64>() / 4.0,
            "Untyped" => chance("EffectiveBlockChance"),
            _ => HIT_TYPES
                .iter()
                .find(|(name, ..)| *name == category)
                .map_or(0.0, blocked),
        };
        let enemy_skill_time = self.defense.number("enemySkillTime").unwrap_or(0.0);
        EnergyGain::new(
            meta.skill.data("energyOnBlock"),
            if enemy_skill_time > 0.0 {
                block_chance / enemy_skill_time
            } else {
                0.0
            },
        )
    }

    /// Energy of continuous dodge rolls. The distance of a roll scales with the square root of the
    /// movement speed, and its time with the inverse square root of the movement and roll speed.
    /// Each whole meter gives Energy.
    fn dodge_roll_energy(&self, meta: &MetaGem<'_>) -> EnergyGain {
        let mut cfg = EvalConfig::default();
        cfg.conditions
            .insert("DodgeRolledRecently".to_owned(), true);
        let db = &self.env.db;
        let factor = |stat: &str| {
            (1.0 + db.sum(ModType::Inc, &[stat], &cfg) / 100.0) * db.more(&[stat], &cfg)
        };
        let value =
            |stat: &str, base: f64| (base + db.sum(ModType::Base, &[stat], &cfg)) * factor(stat);
        let out = |name: &str| self.defense.number(name).unwrap_or(1.0);
        let movement_speed = out("MovementSpeedMod");
        let roll_speed = factor("DodgeRollSpeed") * movement_speed;
        let per_event = meta.skill.data("energyPerMetreDodgeRolling");
        if db.flag(&["Condition:CannotDodgeRoll"], &cfg) || roll_speed <= 0.0 {
            return EnergyGain::new(per_event, 0.0);
        }
        // The distance is truncated to 0.1 meters.
        let distance = value("DodgeRollDistance", DODGE_ROLL.0) * movement_speed.sqrt();
        let distance = (distance * 10.0 + EPSILON).floor() / 10.0;
        let meters = (distance + EPSILON).floor();
        let action_speed = out("ActionSpeedMod");
        let time = value("DodgeRollTime", DODGE_ROLL.1) / roll_speed.sqrt() / action_speed;
        let mut gain = EnergyGain::new(per_event, meters / time);
        if self.defense.breakdowns.is_some() {
            // `CalcTriggers.lua:414-419`.
            gain.lines = vec![
                format!(
                    "^8({} whole meters of a {}m roll, {} rolls per second)",
                    d(meters),
                    f(distance, 2),
                    f(1.0 / time, 2)
                ),
                format!(
                    "^8({}s roll time, 1s / sqrt({} roll speed x movement speed) / {} action \
                     speed)",
                    f(time, 3),
                    f(roll_speed, 2),
                    f(action_speed, 2)
                ),
            ];
        }
        gain
    }
}

/// The lines of the base Energy of the Shocks, Ignites, and Freezes that a skill inflicts, each a
/// rate and its Energy (`calcAilmentEnergy`, `CalcTriggers.lua:252-268`).
fn ailment_lines(
    [shock, ignite, freeze]: [(f64, f64); 3],
    (frozen_time, env): (f64, &crate::calc::setup::Env),
    meta: &MetaGem<'_>,
    max_award: f64,
    capped: bool,
) -> Vec<String> {
    let mut lines = Vec::new();
    if shock.0 > 0.0 {
        lines.push(format!(
            "^8{} Shocks per second, {} base Energy each (Monster Power)",
            f(shock.0, 2),
            f(shock.1, 2)
        ));
    }
    if ignite.0 > 0.0 {
        lines.push(format!(
            "^8{} Ignites per second, {} base Energy each (Monster Power x unmitigated Ignite \
             damage / enemy Ailment Threshold, up to Monster Power)",
            f(ignite.0, 2),
            f(ignite.1, 2)
        ));
    }
    if freeze.0 > 0.0 {
        let constants = &env.game_constants;
        lines.push(format!(
            "^8{} Freezes per second, {} base Energy each (Monster Power x {})",
            f(freeze.0, 2),
            f(freeze.1, 2),
            d(meta.skill.data("energyPerPowerOnFreeze"))
        ));
        lines.push(format!(
            "^8(frozen for {}s, each Freeze adds {}% to the Freeze threshold for {}s, stacking)",
            f(frozen_time, 2),
            d(constants.freeze_threshold_modifier),
            d(constants.freeze_modifier_duration)
        ));
    }
    if capped {
        lines.push(format!(
            "^8(each capped at {} base Energy, as no more can be stored)",
            f(max_award, 2)
        ));
    }
    lines
}
