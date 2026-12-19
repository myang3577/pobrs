//! Skills that trigger when another skill of the player is used or hits (`defaultTriggerHandler`).

use pob_core::breakdown::CalcBreakdown;
use pob_core::breakdown::lua_format::ne;
use pob_core::mod_db::{ModStore, ModType};
use pob_data_gen::game_data::SkillDef;

use super::sources::{Source, SourceKind, SourceRule};
use super::{PreparedSkill, SkillInstance, SkillKey, Trigger, TriggerContext, TriggerEffect};
use crate::calc::breakdown::calcs::offense::triggers::{
    self as calcs, CooldownText, SkillRateText, SourceText, TriggerChance,
};
use crate::calc::offense::mechanics::skill_cooldown;
use crate::calc::offense::skill_stats;
use crate::calc::output::CalcOutput;
use crate::calc::skill;

/// Tolerance of counts that should be whole numbers.
const EPSILON: f64 = 1e-9;

/// How the source of a trigger is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Best {
    /// The skill with the highest rate.
    Fastest,
    /// The skill with the most critical hits.
    Critical,
    /// The skill with the most critical hits that deal elemental damage.
    ElementalCritical,
}

/// What triggers a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    /// A hit of the source.
    Hit,
    /// A critical hit of the source.
    CriticalHit,
    /// The use of the source, so its hits do not matter.
    Use,
}

/// Chance to trigger a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Chance {
    /// The skill has no chance of its own.
    Always,
    /// `TriggerChance` modifiers.
    Modifiers,
    /// Each stat set has a share that is proportional to its attribute.
    Attribute,
}

/// How a skill is triggered.
#[derive(Debug, Clone, Copy)]
pub(super) struct TriggerConfig {
    best: Best,
    kind: SourceKind,
    event: Event,
    chance: Chance,
    /// The triggered skill keeps hitting for its duration and overlaps earlier triggers.
    overlaps: bool,
    /// Only skills that the gem of the triggered skill supports can trigger it.
    from_support: bool,
    /// Skills that are themselves triggered can trigger it.
    allow_triggered: bool,
    condition: Condition,
}

/// What the event of the source must also do to trigger the skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Condition {
    /// Nothing.
    None,
    /// Kill the enemy, which the breakdown assumes of each event (`assumingEveryHitKills`).
    Kill,
}

/// A trigger on any hit of the player.
const ON_HIT: TriggerConfig = TriggerConfig {
    best: Best::Fastest,
    kind: SourceKind::Any,
    event: Event::Hit,
    chance: Chance::Always,
    overlaps: false,
    from_support: false,
    allow_triggered: true,
    condition: Condition::None,
};

/// A trigger on any critical hit of the player. Some skills set `triggerOnCrit` with a stat, and
/// others with the passive skill that grants the trigger.
const ON_CRIT: TriggerConfig = TriggerConfig {
    best: Best::Critical,
    event: Event::CriticalHit,
    ..ON_HIT
};

/// A trigger on the use of a supported skill.
const ON_SUPPORTED_USE: TriggerConfig = TriggerConfig {
    event: Event::Use,
    from_support: true,
    ..ON_HIT
};

/// A trigger on a hit of a supported skill, with a chance from modifiers.
const ON_SUPPORTED_HIT: TriggerConfig = TriggerConfig {
    from_support: true,
    chance: Chance::Modifiers,
    ..ON_HIT
};

/// Trigger of a skill by its id (`configTable`).
pub(super) fn config(skill_id: &str) -> Option<TriggerConfig> {
    Some(match skill_id {
        "ElementalExpressionTriggeredPlayer" => TriggerConfig {
            kind: SourceKind::MeleeAttack,
            chance: Chance::Attribute,
            ..ON_CRIT
        },
        "ElementalStormPlayer" => TriggerConfig {
            best: Best::ElementalCritical,
            kind: SourceKind::Spell,
            overlaps: true,
            ..ON_CRIT
        },
        "HollowResonancePlayer" | "UniqueBreachLightningBoltPlayer" => ON_CRIT,
        "RainOfBladesTriggeredPlayer" => TriggerConfig {
            kind: SourceKind::ProjectileAttack,
            ..ON_HIT
        },
        "UniqueDuskVigilTriggeredBlazingClusterPlayer" => TriggerConfig {
            kind: SourceKind::Spell,
            event: Event::Use,
            ..ON_HIT
        },
        "UniqueEarthboundTriggeredSparkPlayer" => TriggerConfig {
            chance: Chance::Modifiers,
            condition: Condition::Kill,
            ..ON_HIT
        },
        "TriggeredManaFlarePlayer" => TriggerConfig {
            best: Best::Critical,
            kind: SourceKind::Spell,
            from_support: true,
            allow_triggered: false,
            ..ON_HIT
        },
        "TriggeredManaFlareAttackPlayer" => TriggerConfig {
            best: Best::Critical,
            kind: SourceKind::Attack,
            from_support: true,
            allow_triggered: false,
            ..ON_HIT
        },
        "DoomBlastPlayer" => TriggerConfig {
            allow_triggered: false,
            condition: Condition::Kill,
            ..ON_SUPPORTED_USE
        },
        "TriggeredDecayingHexPlayer"
        | "TriggeredCorruptingCryPlayer"
        | "TriggeredCorruptingCryTwoPlayer"
        | "TriggeredCorruptingCryThreePlayer"
        | "TriggeredBrambleslamPlayer"
        | "TriggeredCraterPlayer" => ON_SUPPORTED_USE,
        "TriggeredVolcanicEruptionPlayer" => TriggerConfig {
            allow_triggered: false,
            ..ON_SUPPORTED_HIT
        },
        "TriggeredFieryDeathPlayer"
        | "TriggeredLightningDetonateDeadPlayer"
        | "TriggeredSupportFrozenSpiteIceFragmentPlayer"
        | "TriggeredBoneShrapnelPlayer" => TriggerConfig {
            condition: Condition::Kill,
            ..ON_SUPPORTED_HIT
        },
        "TriggeredFanTheFlamesPlayer" | "TriggeredFanTheFlamesPlayerTwo" => TriggerConfig {
            kind: SourceKind::Attack,
            ..ON_SUPPORTED_HIT
        },
        "TriggeredFanTheFlamesSpellPlayer" | "TriggeredFanTheFlamesSpellPlayerTwo" => {
            TriggerConfig {
                kind: SourceKind::Spell,
                ..ON_SUPPORTED_HIT
            }
        }
        _ => return None,
    })
}

impl TriggerConfig {
    /// Whether `source` is a better source than `current`.
    fn is_better(self, source: &Source<'_>, current: Option<&Source<'_>>) -> bool {
        match (self.best, current) {
            (Best::ElementalCritical, _) if !source.hits.elemental => false,
            (_, None) => true,
            (Best::Fastest, Some(current)) => source.hits.rate() > current.hits.rate(),
            (_, Some(current)) => source.hits.crit_rate() > current.hits.crit_rate(),
        }
    }

    /// Chance in percent that one use or hit of the source triggers the skill, with the lines of
    /// each factor.
    fn chance(self, triggered: &PreparedSkill<'_>, source: &Source<'_>) -> TriggerChance {
        let mut own = (self.chance == Chance::Modifiers).then(|| {
            triggered
                .db
                .sum(ModType::Base, &["TriggerChance"], &triggered.cfg)
        });
        let on_crit = self.event == Event::CriticalHit
            || triggered.data("triggerOnCrit") != 0.0
            || triggered.db.flag(&["TriggerOnCrit"], &triggered.cfg);
        let attack = source.skill.has_type("Melee") || source.skill.has_type("Attack");
        let mut chance = TriggerChance {
            chance: 100.0,
            lines: Vec::new(),
        };
        let name = &source.main.skill.name;
        if (attack || on_crit) && self.event != Event::Use {
            let hits = &source.hits;
            let ((single, both), label) = if on_crit {
                let stat = |skill: &PreparedSkill<'_>| {
                    skill.setup.data.get("chanceToTriggerOnCrit").copied()
                };
                own = own
                    .or_else(|| stat(triggered))
                    .or_else(|| stat(&source.skill));
                (
                    (hits.crit_chance, hits.both_hands_crit_chance),
                    "crit chance",
                )
            } else {
                ((hits.hit_chance, hits.both_hands_hit_chance), "hit chance")
            };
            // The critical hit chance already includes the hit chance.
            let value = both.unwrap_or(single);
            if ne(value, 100.0) {
                chance.apply(value, || match both {
                    Some(_) => {
                        format!("{name} effective {label} for skills that hit with both weapons")
                    }
                    None => format!("{name} {label}"),
                });
            }
        }
        if let Some(own) = own.filter(|own| ne(*own, 100.0)) {
            chance.apply(own, || "chance to trigger".to_owned());
        }
        chance
    }
}

/// The trigger rate of a skill, and what it comes from.
struct RateParts<'a> {
    /// Trigger rate before the share of the selected effect.
    rate: f64,
    /// Highest rate that the cooldown allows.
    cap: Option<f64>,
    /// Whether the cooldown rounds up to the server tick.
    per_tick: bool,
    chance: TriggerChance,
    cooldown: CooldownText<'a>,
}

/// Trigger rate of a source with a cooldown on the triggered skill. The source wastes its events
/// during the cooldown, so the cooldown rounds up to a whole number of events. The chance then
/// adds the expected wait of a geometric distribution.
fn cooldown_aligned_rate(source_rate: f64, cooldown: f64, chance: f64, keeps_cooldown: f64) -> f64 {
    let interval = 1.0 / source_rate;
    let events = (cooldown / interval - EPSILON).ceil().max(1.0);
    1.0 / ((events - 1.0) * interval * (1.0 - keeps_cooldown) + interval / chance * 100.0)
}

impl TriggerContext<'_> {
    /// Trigger of a skill that other skills of the player trigger.
    pub(super) fn skill_trigger(
        &self,
        triggered: &SkillInstance<'_, '_>,
        config: TriggerConfig,
        waiting: &[SkillKey],
    ) -> Trigger {
        let rule = SourceRule {
            kind: config.kind,
            needs_hit: config.event != Event::Use,
            allow_fake_hit: false,
            allow_triggered: config.allow_triggered,
        };
        let mut best: Option<Source<'_>> = None;
        for source in self.sources(rule, waiting) {
            if (!config.from_support || self.is_supported(&source, triggered))
                && config.is_better(&source, best.as_ref())
            {
                best = Some(source);
            }
        }
        let triggered_name = &triggered.main.skill.name;
        let Some(source) = best else {
            return Trigger::self_cast(format!("No {triggered_name} Triggering Skill Found"));
        };
        let mods = source.skill.triggered_skill_mods();
        let mut prepared = self.prepare(triggered.main, triggered.slot);
        prepared.db.add_list(&mods);
        let source_rate = if config.event == Event::Use {
            source.hits.speed
        } else {
            source.hits.rate()
        };
        let parts = self.trigger_rate(triggered, &prepared, config, &source, source_rate);
        let share = (config.chance == Chance::Attribute)
            .then(|| self.attribute_share(triggered.main.skill, &prepared))
            .flatten();
        let rate = parts.rate * share.as_ref().map_or(1.0, |(share, _)| *share);
        let mut outputs = vec![
            ("EffectiveSourceRate", source_rate),
            ("SkillTriggerRate", rate),
        ];
        outputs.extend(parts.cap.map(|cap| ("TriggerRateCap", cap)));
        let breakdowns = if self.defense.breakdowns.is_some() {
            let source = SourceText {
                name: &source.main.skill.name,
                spell: source.skill.has_type("Spell"),
                rate: source_rate,
                every_hit_kills: config.condition == Condition::Kill,
                on_use: config.event == Event::Use,
            };
            let skill_rate = SkillRateText {
                source_rate,
                chance: &parts.chance,
                ignores_tick_rate: !parts.per_tick,
                cap: parts.cooldown.cap,
                rate: parts.rate,
                share,
            };
            vec![
                ("TriggerRateCap", calcs::rate_cap(&parts.cooldown)),
                ("EffectiveSourceRate", calcs::source_rate(&source)),
                ("SkillTriggerRate", calcs::skill_rate(&skill_rate)),
            ]
            .into_iter()
            .map(|(name, lines)| (name, CalcBreakdown::lines(lines)))
            .collect()
        } else {
            Vec::new()
        };
        Trigger::Effect(TriggerEffect {
            name: triggered_name.clone(),
            info: format!("{triggered_name}'s Trigger: {}", source.main.skill.name),
            rate,
            overlaps: config
                .overlaps
                .then(|| self.duration(&prepared))
                .flatten()
                .map(|duration| rate * duration),
            mods,
            outputs,
            breakdowns,
        })
    }

    /// Trigger rate, the highest rate that the cooldown allows, and what they come from.
    fn trigger_rate<'s>(
        &self,
        triggered: &'s SkillInstance<'_, '_>,
        prepared: &PreparedSkill<'_>,
        config: TriggerConfig,
        source: &Source<'_>,
        source_rate: f64,
    ) -> RateParts<'s> {
        let tick_rate = self.env.misc.server_tick_rate;
        let cooldown = skill_cooldown(
            &prepared.db,
            &prepared.cfg,
            &prepared.setup,
            prepared.level_def(triggered.main.skill),
            tick_rate,
        );
        // The chance to keep the cooldown only matters for average cooldowns.
        let keeps_cooldown = if self.env.config.text("cooldownMode") == Some("AVERAGE") {
            prepared
                .db
                .sum(ModType::Base, &["CooldownChanceNotConsume"], &prepared.cfg)
                .clamp(0.0, 1.0)
        } else {
            0.0
        };
        let per_tick = prepared.data("ignoresTickRate") == 0.0
            && cooldown.is_none_or(|cooldown| cooldown.rounded);
        let time = cooldown.map_or(0.0, |cooldown| {
            if per_tick {
                cooldown.value
            } else {
                cooldown.unrounded
            }
        });
        let cap = (time > 0.0).then(|| 1.0 / (time * (1.0 - keeps_cooldown)));
        let chance = config.chance(prepared, source);
        let rate = if source_rate == 0.0 || chance.chance <= 0.0 {
            0.0
        } else if per_tick {
            cooldown_aligned_rate(source_rate, time, chance.chance, keeps_cooldown)
        } else {
            let rate = source_rate * chance.chance / 100.0;
            cap.map_or(rate, |cap| rate.min(cap))
        };
        let (db, cfg) = (&prepared.db, &prepared.cfg);
        let base = prepared.setup.data.get("cooldown").copied().or_else(|| {
            prepared
                .level_def(triggered.main.skill)
                .and_then(|level| level.cooldown)
        });
        let cooldown = CooldownText {
            trigger_name: &triggered.main.skill.name,
            override_value: db
                .override_val(&["CooldownRecovery"], cfg)
                .and_then(|value| value.as_number()),
            base,
            added: db.sum(ModType::Base, &["CooldownRecovery"], cfg),
            temporalis: base.map_or(0.0, |_| {
                db.sum(ModType::Base, &["CooldownRecoveryFromTemporalis"], cfg)
            }),
            recovery: prepared.factor("CooldownRecovery"),
            adjusted: cooldown.map_or(0.0, |cooldown| cooldown.unrounded),
            cooldown: time,
            ignores_tick_rate: !per_tick,
            tick_time: 1.0 / tick_rate,
            keeps_cooldown,
            cap: cap.unwrap_or(f64::INFINITY),
        };
        RateParts {
            rate,
            cap,
            per_tick,
            chance,
            cooldown,
        }
    }

    /// Whether the gem that grants the triggered skill supports the source.
    fn is_supported(&self, source: &Source<'_>, triggered: &SkillInstance<'_, '_>) -> bool {
        let Some(gem) = triggered.main.gem else {
            return false;
        };
        let mut types = source.main.skill.skill_types.iter().cloned().collect();
        skill::link_supports(
            source.main.group_gems,
            self.data,
            source.main.skill,
            &mut types,
        )
        .iter()
        .any(|(_, support_gem)| std::ptr::eq(*support_gem, gem))
    }

    /// Share of the triggers that use the selected effect of Elemental Expression, and what it
    /// is.
    fn attribute_share(
        &self,
        skill: &SkillDef,
        prepared: &PreparedSkill<'_>,
    ) -> Option<(f64, String)> {
        let label = skill
            .stat_sets
            .get(prepared.setup.stat_set_index)
            .and_then(|set| set.label.as_deref())?;
        let attribute = match label {
            "Fiery Explosion" => "Str",
            "Icy Wave" => "Int",
            "Arcing Bolt" => "Dex",
            _ => return None,
        };
        let value = |name: &str| self.defense.number(name).unwrap_or(0.0);
        let total = value("Str") + value("Dex") + value("Int");
        let share = if total > 0.0 {
            value(attribute) / total
        } else {
            1.0 / 3.0
        };
        Some((
            share,
            format!("{label} chance, {attribute} / total attributes"),
        ))
    }

    fn duration(&self, skill: &PreparedSkill<'_>) -> Option<f64> {
        let mut out = CalcOutput::default();
        skill_stats::record(self.env, &skill.db, &skill.cfg, &skill.setup, &mut out);
        out.number("Duration")
    }
}

#[cfg(test)]
mod tests {
    use super::cooldown_aligned_rate;

    fn near(actual: f64, expected: f64) -> bool {
        (actual - expected).abs() < 1e-9
    }

    #[test]
    fn cooldown_rounds_up_to_source_events() {
        // A source with 4 events per second wastes the event at 0.25 s of a 0.3 s cooldown.
        assert!(near(cooldown_aligned_rate(4.0, 0.3, 100.0, 0.0), 2.0));
        assert!(near(cooldown_aligned_rate(4.0, 0.0, 100.0, 0.0), 4.0));
    }

    #[test]
    fn chance_adds_the_expected_wait() {
        assert!(near(cooldown_aligned_rate(4.0, 0.0, 50.0, 0.0), 2.0));
        assert!(near(cooldown_aligned_rate(4.0, 0.3, 50.0, 0.0), 1.0 / 0.75));
        // A trigger that never starts the cooldown loses no events.
        assert!(near(cooldown_aligned_rate(4.0, 0.3, 50.0, 1.0), 2.0));
    }
}
