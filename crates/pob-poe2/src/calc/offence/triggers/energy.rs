//! Meta gems (`metaGemTriggerHandler`).
//!
//! A meta gem gains Energy from an event, such as a Block. At maximum Energy it triggers every
//! skill socketed in it and discards the rest. The maximum is the sum of the Energy costs of the
//! skills. An Invocation stores Energy up to its own maximum and spends the costs on each trigger.

use pob_core::build_xml::GemSpec;
use pob_core::mod_db::{EvalConfig, ModStore, ModType};
use pob_data_gen::game_data::SkillDef;

use super::freeze::{FreezePenalty, freeze_rate};
use super::sources::{Source, SourceKind, SourceRule, is_disabled};
use super::{PreparedSkill, SkillInstance, SkillKey, TriggerContext, TriggerEffect};
use crate::calc::offence::SERVER_TICK_RATE;
use crate::calc::offence::mechanics::skill_cooldown;
use crate::calc::skill::{self, MainSkill};

/// Power of a unique enemy, which upstream assumes without a `monsterPower` input.
const UNIQUE_MONSTER_POWER: f64 = 20.0;
/// Base distance in metres and base time in seconds of a dodge roll.
const DODGE_ROLL: (f64, f64) = (4.6, 1.0);
/// Tolerance of counts that should be whole numbers.
const EPSILON: f64 = 1e-9;

/// What gives a meta gem Energy.
#[derive(Debug, Clone, Copy)]
enum EnergySource {
    /// Hits of the player. The text is the `skillData` key of the Energy per Monster Power.
    Hits {
        energy_key: &'static str,
        on_crit: bool,
        kind: SourceKind,
    },
    /// Elemental Ailments that the player inflicts with hits.
    Ailments,
    Blocks,
    DodgeRolls,
    CharmCharges,
}

/// Energy source of a meta gem, by the hidden support that it applies to its skills.
fn energy_source(support_id: &str) -> Option<EnergySource> {
    let hits = |energy_key, on_crit, kind| EnergySource::Hits {
        energy_key,
        on_crit,
        kind,
    };
    Some(match support_id {
        "SupportMetaCastOnCritPlayer" => hits("energyPerPowerOnCrit", true, SourceKind::Any),
        "SupportMetaCastFireSpellOnHitPlayer" | "SupportMetaCastLightningSpellOnHitPlayer" => {
            hits("energyPerPowerOnMeleeHit", false, SourceKind::MeleeAttack)
        }
        "SupportMetaCastOnElementalAilmentPlayer" | "SupportElementalInvocationPlayer" => {
            EnergySource::Ailments
        }
        "SupportMetaCastOnBlockPlayer" | "SupportMetaCastCurseOnBlockPlayer" => {
            EnergySource::Blocks
        }
        "SupportMetaCastOnDodgePlayer" => EnergySource::DodgeRolls,
        "SupportMetaCastOnCharmUsePlayer" => EnergySource::CharmCharges,
        _ => return None,
    })
}

/// Energy that one event gives and how often the event happens.
#[derive(Debug, Clone, Copy)]
struct EnergyGain {
    per_event: f64,
    events_per_second: f64,
}

/// Energy gains round down to 0.01.
fn round_energy(energy: f64, mult: f64) -> f64 {
    (energy * mult * 100.0 + EPSILON).floor() / 100.0
}

/// A meta gem with the skills that it triggers.
struct MetaGem<'a> {
    main: MainSkill<'a>,
    skill: PreparedSkill<'a>,
    source: EnergySource,
    /// Energy cost of each skill that the meta gem triggers.
    costs: Vec<f64>,
}

impl MetaGem<'_> {
    fn is_invocation(&self) -> bool {
        self.skill.has_type("Invocation")
    }

    /// Energy that one trigger of all the skills spends.
    fn energy_per_trigger(&self) -> f64 {
        let own = if self.is_invocation() {
            0.0
        } else {
            self.skill.data("maxEnergy")
        };
        let socketed =
            self.is_invocation() || self.skill.data("maxEnergyFromSocketedSkills") != 0.0;
        own + if socketed {
            self.costs.iter().sum()
        } else {
            0.0
        }
    }

    /// Energy that an Invocation can store.
    fn capacity(&self) -> Option<f64> {
        self.is_invocation().then(|| {
            let energy = self.skill.data("maxEnergy") * self.skill.factor("MaximumEnergy");
            (energy + 0.5).floor()
        })
    }

    /// Chance in the range 0 to 1 of a stat of the meta gem.
    fn chance(&self, stat: &str) -> f64 {
        let chance = self.skill.db.sum(ModType::Base, &[stat], &self.skill.cfg);
        chance.min(100.0) / 100.0
    }

    /// Possible amounts of Energy that one trigger saves, with their chances. Each skill rolls
    /// separately to refund half of the Energy it spent, and for Invocations to consume only half
    /// of its cost.
    fn savings(&self) -> Vec<(f64, f64)> {
        let refund = self.chance("EnergyRefundChance");
        let half = self.chance("EnergyConsumeHalfChance");
        let mut savings = vec![(0.0, 1.0)];
        if refund <= 0.0 && half <= 0.0 {
            return savings;
        }
        for cost in &self.costs {
            let outcomes = [
                (0.0, (1.0 - half) * (1.0 - refund)),
                (cost / 2.0, half * (1.0 - refund) + (1.0 - half) * refund),
                (cost * 0.75, half * refund),
            ];
            savings = savings
                .iter()
                .flat_map(|(saved, chance)| {
                    outcomes
                        .iter()
                        .filter(|(_, odds)| *odds > 0.0)
                        .map(move |(amount, odds)| (saved + amount, chance * odds))
                })
                .collect();
        }
        savings
    }

    /// Average number of events and average Energy that one trigger takes. Unless the gem keeps
    /// its excess Energy, each trigger takes a whole number of events.
    fn trigger_cost(&self, energy_per_event: f64) -> (f64, f64) {
        let max = self.energy_per_trigger();
        let (mut events, mut energy) = (0.0, 0.0);
        for (saved, chance) in self.savings() {
            let to_max = (max - saved) / energy_per_event;
            events += chance
                * if self.is_invocation() {
                    to_max
                } else {
                    (to_max - EPSILON).ceil()
                };
            energy += chance * (max - saved);
        }
        (events, energy)
    }
}

/// Highest trigger rate that the cooldown of a skill allows.
fn cooldown_cap(
    ctx: &TriggerContext<'_>,
    skill: &PreparedSkill<'_>,
    def: &SkillDef,
) -> Option<f64> {
    let tick_rate = ctx.env.misc("ServerTickRate", SERVER_TICK_RATE);
    skill_cooldown(
        &skill.db,
        &skill.cfg,
        &skill.setup,
        skill.level_def(def),
        tick_rate,
    )
    .map(|cooldown| 1.0 / cooldown.value)
}

impl<'a> TriggerContext<'a> {
    /// Trigger of a skill that is socketed in a meta gem.
    pub(super) fn meta_gem_trigger(
        &self,
        triggered: &SkillInstance<'_, '_>,
        waiting: &[SkillKey],
    ) -> Option<TriggerEffect> {
        let skill = triggered.main;
        let mut types = skill.skill.skill_types.iter().cloned().collect();
        let (source, meta_gem) = skill::link_supports(skill.group_gems, self.data, &mut types)
            .into_iter()
            .find_map(|(support, gem)| Some((energy_source(&support.id)?, gem)))?;
        let prepared = self.prepare(skill, triggered.slot);
        if prepared.data("energyPerCastTimeMs") == 0.0 {
            return None;
        }
        let meta = self.meta_gem(triggered, meta_gem, source)?;
        let energy_per_trigger = meta.energy_per_trigger();
        let cannot_store = meta
            .capacity()
            .is_some_and(|capacity| energy_per_trigger > capacity);
        if energy_per_trigger <= 0.0 || cannot_store {
            return None;
        }
        let (gain, has_source) = self.energy_gain(&meta, waiting)?;
        let mods = meta.skill.triggered_skill_mods();
        if gain.per_event * gain.events_per_second <= 0.0 {
            return has_source.then(|| TriggerEffect {
                mods,
                outputs: vec![("SkillTriggerRate", 0.0)],
                ..TriggerEffect::default()
            });
        }
        let (events, energy) = meta.trigger_cost(gain.per_event);
        let mut cap = cooldown_cap(self, &prepared, skill.skill);
        if let Some(capacity) = meta.capacity() {
            // Each use of an Invocation triggers as often as the stored Energy pays for.
            let triggers = (capacity / energy + EPSILON).floor();
            let use_cap =
                cooldown_cap(self, &meta.skill, meta.main.skill).map(|rate| triggers * rate);
            cap = match (cap, use_cap) {
                (Some(cap), Some(use_cap)) => Some(cap.min(use_cap)),
                (cap, use_cap) => cap.or(use_cap),
            };
        }
        let rate = gain.events_per_second / events;
        let rate = cap.map_or(rate, |cap| rate.min(cap));
        let mut outputs = vec![
            ("EnergyPerSecond", gain.per_event * gain.events_per_second),
            ("MaxEnergy", energy_per_trigger),
            ("SkillTriggerRate", rate),
        ];
        outputs.extend(cap.map(|cap| ("TriggerRateCap", cap)));
        Some(TriggerEffect {
            rate,
            overlaps: None,
            mods,
            outputs,
        })
    }

    /// The meta gem `gem` in the socket group of the triggered skill.
    fn meta_gem(
        &self,
        triggered: &SkillInstance<'_, '_>,
        gem: &GemSpec,
        source: EnergySource,
    ) -> Option<MetaGem<'a>> {
        let mut meta = None;
        let mut costs = Vec::new();
        for (main, slot) in self.active_skills() {
            if !std::ptr::eq(main.group_gems, triggered.main.group_gems) {
                continue;
            }
            let skill = self.prepare(&main, slot);
            let cast_time_ms = skill.data("energyPerCastTimeMs");
            if cast_time_ms != 0.0 && !is_disabled(self, &main, &skill) {
                // Modifiers to the total cast time count twice.
                let added = skill.db.sum(ModType::Base, &["TotalCastTime"], &skill.cfg);
                let time = main.skill.cast_time.unwrap_or(0.0) + added * 2.0;
                costs.push(time * 1000.0 / cast_time_ms);
            }
            if skill.has_type("Meta") && main.gem.is_some_and(|own| std::ptr::eq(own, gem)) {
                meta = Some((main, skill));
            }
        }
        meta.map(|(main, skill)| MetaGem {
            main,
            skill,
            source,
            costs,
        })
    }

    /// Energy gain of a meta gem, and whether a skill causes it. `None` when nothing can.
    fn energy_gain(&self, meta: &MetaGem<'_>, waiting: &[SkillKey]) -> Option<(EnergyGain, bool)> {
        let energy_mult = meta.skill.factor("EnergyGenerated");
        let own = |gain: EnergyGain| {
            let per_event = round_energy(gain.per_event, energy_mult);
            Some((EnergyGain { per_event, ..gain }, false))
        };
        match meta.source {
            EnergySource::Blocks => own(self.block_energy(meta)),
            EnergySource::DodgeRolls => own(self.dodge_roll_energy(meta)),
            EnergySource::CharmCharges => own(EnergyGain {
                per_event: meta.skill.data("energyPerCharmCharge"),
                events_per_second: self
                    .env
                    .config
                    .number("multiplierCharmChargesUsedPerSecond")
                    .unwrap_or(0.0),
            }),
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
            let mult = source
                .skill
                .db
                .more(&["EnergyGeneratedFromSkill"], &source.skill.cfg)
                * energy_mult;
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
            if best.is_none_or(|(_, rate)| trigger_rate > rate) {
                best = Some((EnergyGain { per_event, ..gain }, trigger_rate));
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
        Some(EnergyGain {
            per_event: (meta.skill.data(energy_key) * power * damage / threshold)
                .min(power)
                .min(max_award),
            events_per_second: hits.rate() * hits.dps_multiplier * chance / 100.0,
        })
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
        let freezes = if buildup > 0.0 {
            let duration_mod = source.out.number("FreezeDurationMod").unwrap_or(1.0);
            let penalty = FreezePenalty {
                threshold: env.game_const("FreezeThresholdModifier", 500.0) / 100.0,
                duration: env.game_const("FreezeModifierDuration", 14.0),
            };
            let frozen_time = env.game_const("FreezeDuration", 4.0) * duration_mod;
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
        (rate > 0.0).then(|| EnergyGain {
            per_event: energy / rate,
            events_per_second: rate,
        })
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
        let chance = |name: &str| self.defence.number(name).unwrap_or(0.0) / 100.0;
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
        let enemy_skill_time = self.defence.number("enemySkillTime").unwrap_or(0.0);
        EnergyGain {
            per_event: meta.skill.data("energyOnBlock"),
            events_per_second: if enemy_skill_time > 0.0 {
                block_chance / enemy_skill_time
            } else {
                0.0
            },
        }
    }

    /// Energy of continuous dodge rolls. The distance of a roll scales with the square root of the
    /// movement speed, and its time with the inverse square root of the movement and roll speed.
    /// Each whole metre gives Energy.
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
        let out = |name: &str| self.defence.number(name).unwrap_or(1.0);
        let movement_speed = out("MovementSpeedMod");
        let roll_speed = factor("DodgeRollSpeed") * movement_speed;
        let per_event = meta.skill.data("energyPerMetreDodgeRolling");
        if db.flag(&["Condition:CannotDodgeRoll"], &cfg) || roll_speed <= 0.0 {
            return EnergyGain {
                per_event,
                events_per_second: 0.0,
            };
        }
        // The distance is truncated to 0.1 metres.
        let distance = value("DodgeRollDistance", DODGE_ROLL.0) * movement_speed.sqrt();
        let metres = ((distance * 10.0 + EPSILON).floor() / 10.0 + EPSILON).floor();
        let time = value("DodgeRollTime", DODGE_ROLL.1) / roll_speed.sqrt() / out("ActionSpeedMod");
        EnergyGain {
            per_event,
            events_per_second: metres / time,
        }
    }
}
