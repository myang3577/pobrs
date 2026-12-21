//! Meta gems (`metaGemTriggerHandler`).
//!
//! A meta gem gains Energy from an event, such as a Block. At maximum Energy it triggers every
//! skill socketed in it and discards the rest. The maximum is the sum of the Energy costs of the
//! skills. An Invocation stores Energy up to its own maximum and spends the costs on each trigger.

use pob_core::breakdown::CalcBreakdown;
use pob_core::build_xml::GemSpec;
use pob_core::calc_mode::tabulated_mods;
use pob_core::mod_db::{Mod, ModStore, ModType};
use pob_data_gen::game_data::{SkillDef, SupportedActor};

mod gain;

use super::sources::{SourceKind, is_disabled};
use super::{PreparedSkill, SkillInstance, SkillKey, Trigger, TriggerContext, TriggerEffect};
use crate::calc::breakdown::calcs::offense::triggers::energy::{
    self as calcs, EnergyText, MaxEnergyText, TriggerText,
};
use crate::calc::offense::mechanics::{Cooldown, skill_cooldown};
use crate::calc::skill::{self, MainSkill};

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

impl EnergySource {
    /// What gains the Energy, as the breakdowns write it (`config.eventName`).
    fn event(self) -> &'static str {
        match self {
            Self::Hits { on_crit: true, .. } => "Critical Hit",
            Self::Hits { .. } => "melee Hit",
            Self::Ailments => "Elemental Ailment",
            Self::Blocks => "Block",
            Self::DodgeRolls => "dodge roll metre",
            Self::CharmCharges => "Charm Charge",
        }
    }
}

/// Energy that one event gives and how often the event happens.
#[derive(Debug, Clone)]
struct EnergyGain {
    /// Energy of one event, rounded down to 0.01.
    per_event: f64,
    events_per_second: f64,
    /// Energy of one event before the multipliers.
    base: f64,
    /// Name of the skill whose hits give the Energy.
    source: Option<String>,
    /// Multiplier of the Energy that the source generates.
    source_mult: f64,
    /// Lines of the base Energy of one event (`energyBreakdown`), when the calculation makes
    /// breakdowns.
    lines: Vec<String>,
}

impl EnergyGain {
    /// `per_event` Energy `events_per_second` times per second, before the multipliers.
    fn new(per_event: f64, events_per_second: f64) -> Self {
        Self {
            per_event,
            events_per_second,
            base: per_event,
            source: None,
            source_mult: 1.0,
            lines: Vec::new(),
        }
    }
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
    /// Name and Energy cost of each skill that the meta gem triggers.
    costs: Vec<(String, f64)>,
}

impl MetaGem<'_> {
    /// What triggers the skills of the meta gem (`infoMessage`): the skill whose events give the
    /// Energy, or the meta gem itself (`CalcTriggers.lua:558-563`).
    fn trigger_info(&self, gain: &EnergyGain, has_source: bool) -> String {
        let name = &self.main.skill.name;
        if has_source {
            format!(
                "{name}'s Trigger: {}",
                gain.source.as_deref().unwrap_or_default()
            )
        } else {
            format!("{name} Trigger")
        }
    }

    /// The trigger of a meta gem whose events give no Energy, so it never triggers. Without a
    /// skill that causes the events, the player uses the skill (`CalcTriggers.lua:470-488`).
    fn without_energy(
        &self,
        gain: &EnergyGain,
        has_source: bool,
        mods: Vec<Mod>,
        breakdowns: bool,
    ) -> Trigger {
        let name = &self.main.skill.name;
        let event = self.source.event();
        if !has_source {
            return Trigger::self_cast(format!("{name} gains no Energy from {event}s"));
        }
        let source = gain.source.as_deref().unwrap_or_default();
        let lines = vec![format!(
            "{name} gains no Energy from {event}s with {source}"
        )];
        Trigger::Effect(TriggerEffect {
            name: name.clone(),
            info: self.trigger_info(gain, has_source),
            mods,
            outputs: vec![("SkillTriggerRate", 0.0)],
            breakdowns: if breakdowns {
                vec![("SkillTriggerRate", CalcBreakdown::lines(lines))]
            } else {
                Vec::new()
            },
            ..TriggerEffect::default()
        })
    }

    /// Why the meta gem cannot trigger its skills with its Energy: none of them costs Energy, or
    /// an Invocation cannot store the cost (`CalcTriggers.lua:449-460`).
    fn energy_problem(&self) -> Option<String> {
        let name = &self.main.skill.name;
        let energy_per_trigger = self.energy_per_trigger();
        if energy_per_trigger <= 0.0 {
            return Some(format!("{name} has no socketed skills that use Energy"));
        }
        self.capacity()
            .is_some_and(|capacity| energy_per_trigger > capacity)
            .then(|| format!("{name} cannot store enough Energy to trigger its socketed skills"))
    }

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
            self.costs.iter().map(|(_, cost)| cost).sum()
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
        for (_, cost) in &self.costs {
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

impl MetaGem<'_> {
    /// `breakdown.MaxEnergy`, `EnergyPerSecond`, and `SkillTriggerRate` of a skill that the meta
    /// gem triggers `rate` times per second, which takes `events` events and has the cap `cap`.
    fn breakdowns(
        &self,
        gain: &EnergyGain,
        (events, rate, cap): (f64, f64, Option<f64>),
    ) -> Vec<(&'static str, CalcBreakdown)> {
        let socketed =
            self.is_invocation() || self.skill.data("maxEnergyFromSocketedSkills") != 0.0;
        let max = MaxEnergyText {
            meta_name: &self.main.skill.name,
            socketed: socketed.then(|| {
                let costs = self.costs.iter();
                costs.map(|(name, cost)| (name.as_str(), *cost)).collect()
            }),
            max: self.energy_per_trigger(),
            capacity: self.capacity(),
        };
        let energy = EnergyText {
            event: self.source.event(),
            source: gain.source.as_deref(),
            base: gain.base,
            lines: gain.lines.clone(),
            source_mult: gain.source_mult,
            energy_mult: self.skill.factor("EnergyGenerated"),
            per_event: gain.per_event,
            rate: gain.events_per_second,
        };
        let trigger = TriggerText {
            energy: &energy,
            max: &max,
            events,
            refund: self.chance("EnergyRefundChance"),
            consume_half: self.chance("EnergyConsumeHalfChance"),
            rate,
            cap,
        };
        // The Energy modifiers are on the meta gem, not on the skill (`CalcTriggers.lua:609`).
        let energy = CalcBreakdown {
            mods: tabulated_mods(&self.skill.db, &self.skill.cfg, None, &["EnergyGenerated"]),
            ..CalcBreakdown::lines(calcs::energy_per_second(&energy))
        };
        vec![
            ("MaxEnergy", CalcBreakdown::lines(calcs::max_energy(&max))),
            ("EnergyPerSecond", energy),
            (
                "SkillTriggerRate",
                CalcBreakdown::lines(calcs::skill_rate(&trigger)),
            ),
        ]
    }
}

/// Cooldown of a skill, which caps its trigger rate.
fn cooldown(
    ctx: &TriggerContext<'_>,
    skill: &PreparedSkill<'_>,
    def: &SkillDef,
) -> Option<Cooldown> {
    let tick_rate = ctx.env.misc.server_tick_rate;
    skill_cooldown(
        &skill.db,
        &skill.cfg,
        &skill.setup,
        skill.level_def(def),
        tick_rate,
    )
}

impl<'a> TriggerContext<'a> {
    /// Trigger of a skill that is socketed in a meta gem.
    pub(super) fn meta_gem_trigger(
        &self,
        triggered: &SkillInstance<'_, '_>,
        waiting: &[SkillKey],
    ) -> Option<Trigger> {
        let skill = triggered.main;
        let mut types = skill.skill.skill_types.iter().cloned().collect();
        // Upstream `triggeredBy`: the first linked support with `isTrigger`.
        let (support, meta_gem) =
            skill::link_supports(skill.group_gems, self.data, skill.skill, &mut types)
                .into_iter()
                .find(|(support, _)| support.supported_actor == SupportedActor::Player)?;
        let prepared = self.prepare(skill, triggered.slot);
        if prepared.data("energyPerCastTimeMs") == 0.0 {
            return None;
        }
        let meta_skill = self.meta_skill(triggered, meta_gem);
        let (source, (main, meta_skill)) = match (energy_source(&support.id), meta_skill) {
            (Some(source), Some(meta_skill)) => (source, meta_skill),
            (_, meta_skill) => {
                // `CalcTriggers.lua:1036-1038`.
                let name = meta_skill.map_or(&support.name, |(main, _)| &main.skill.name);
                return Some(Trigger::self_cast(format!("{name} is not supported yet")));
            }
        };
        let meta = MetaGem {
            main,
            skill: meta_skill,
            source,
            costs: self.energy_costs(triggered),
        };
        let meta_name = &meta.main.skill.name;
        if let Some(message) = meta.energy_problem() {
            return Some(Trigger::self_cast(message));
        }
        let energy_per_trigger = meta.energy_per_trigger();
        let Some((gain, has_source)) = self.energy_gain(&meta, waiting) else {
            let message = format!("No {meta_name} Triggering Skill Found");
            return Some(Trigger::self_cast(message));
        };
        let mods = meta.skill.triggered_skill_mods();
        let breakdowns = self.defense.breakdowns.is_some();
        if gain.per_event * gain.events_per_second <= 0.0 {
            return Some(meta.without_energy(&gain, has_source, mods, breakdowns));
        }
        let info = meta.trigger_info(&gain, has_source);
        let (events, energy) = meta.trigger_cost(gain.per_event);
        let own_cooldown = cooldown(self, &prepared, skill.skill);
        let mut cap = own_cooldown.as_ref().map(|cooldown| 1.0 / cooldown.value);
        let mut cap_lines = own_cooldown
            .as_ref()
            .map(|cooldown| calcs::cooldown_cap(cooldown.value, cooldown.rounded));
        if let Some(capacity) = meta.capacity() {
            // Each use of an Invocation triggers as often as the stored Energy pays for.
            let triggers = (capacity / energy + EPSILON).floor();
            if let Some(meta_cooldown) = cooldown(self, &meta.skill, meta.main.skill)
                && cap.is_none_or(|cap| triggers / meta_cooldown.value < cap)
            {
                cap = Some(triggers / meta_cooldown.value);
                let name = (
                    &*meta.main.skill.name,
                    meta_cooldown.value,
                    meta_cooldown.rounded,
                );
                cap_lines = Some(calcs::invocation_cap((triggers, capacity, energy), name));
            }
        }
        let rate = gain.events_per_second / events;
        let rate = cap.map_or(rate, |cap| rate.min(cap));
        let mut outputs = vec![
            ("EnergyPerSecond", gain.per_event * gain.events_per_second),
            ("MaxEnergy", energy_per_trigger),
            ("SkillTriggerRate", rate),
        ];
        outputs.extend(cap.map(|cap| ("TriggerRateCap", cap)));
        let breakdowns = if breakdowns {
            let mut lines = meta.breakdowns(&gain, (events, rate, cap));
            lines.extend(cap_lines.map(|lines| ("TriggerRateCap", CalcBreakdown::lines(lines))));
            lines
        } else {
            Vec::new()
        };
        Some(Trigger::Effect(TriggerEffect {
            name: meta_name.clone(),
            info,
            rate,
            overlaps: None,
            mods,
            outputs,
            breakdowns,
            ..TriggerEffect::default()
        }))
    }

    /// The meta skill of the gem `gem` in the socket group of the triggered skill
    /// (`findMetaGemSkill`).
    fn meta_skill(
        &self,
        triggered: &SkillInstance<'_, '_>,
        gem: &GemSpec,
    ) -> Option<(MainSkill<'a>, PreparedSkill<'a>)> {
        self.active_skills().find_map(|(main, slot)| {
            if !std::ptr::eq(main.group_gems, triggered.main.group_gems)
                || !main.gem.is_some_and(|own| std::ptr::eq(own, gem))
            {
                return None;
            }
            let skill = self.prepare(&main, slot);
            skill.has_type("Meta").then_some((main, skill))
        })
    }

    /// Name and Energy cost of each skill in the socket group of the triggered skill.
    fn energy_costs(&self, triggered: &SkillInstance<'_, '_>) -> Vec<(String, f64)> {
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
                costs.push((main.skill.name.clone(), time * 1000.0 / cast_time_ms));
            }
        }
        costs
    }
}
