//! The trigger rate of a rule (`defaultTriggerHandler`).

use std::rc::Rc;

use pob_core::breakdown::lua_format::ne;
use pob_core::mod_db::{EvalConfig, ModStore, ModType, ModValue};

use super::super::tick_round;
use super::rotation::{self, Package};
use super::source_rate::{self, is_attack};
use super::sources::{Candidate, Preference, Source, granted_trigger};
use super::text;
use super::{Trigger, TriggerContext, own_cooldown};
use crate::calc::breakdown::calcs::triggers::TriggerText;
use crate::calc::breakdown::calcs::triggers::skill_rate::{self, Simulated, TriggerChance};
use crate::calc::breakdown::calcs::triggers::source_rate::SourceRate;
use crate::calc::modlib::{skill_data, skill_data_flag};
use crate::calc::output::Poe1CalcOutput;

type Accepts<'h> = Box<dyn Fn(&Candidate<'_>) -> bool + 'h>;

/// The skills that share a trigger, with their cache names.
type Shared = (Vec<Package>, Vec<String>);

/// What triggers the skill.
pub(super) enum TriggeredBy<'h> {
    /// The skill itself, or an event that is not a skill.
    Itself,
    /// The best skill that the function accepts.
    Skill(Accepts<'h>),
    /// The skill with the name, at a fixed rate.
    Named(&'static str, f64),
    /// Nothing: a condition of the trigger does not hold, so the player casts the skill. The
    /// text tells why (`infoMessage`).
    Nothing(&'static str),
}

/// How a skill is triggered (`config` of a `configTable` entry).
pub(super) struct Rule<'h> {
    pub(super) triggered_by: TriggeredBy<'h>,
    /// Name of the trigger, when it is not the default name (`triggerName`).
    pub(super) name: Option<String>,
    /// The skills that share the trigger. Without it, the skill has the trigger for itself.
    pub(super) shares: Option<Accepts<'h>>,
    pub(super) preference: Preference,
    /// Lowest cost of a use of the skill that triggers.
    pub(super) minimum_cost: Option<(&'static str, f64)>,
    /// Trigger chance in percent.
    pub(super) chance: Option<f64>,
    /// What else is special about the trigger.
    pub(super) traits: Vec<Trait>,
    /// Trigger rate limit of a skill without a cooldown.
    pub(super) rate_cap: Option<f64>,
    /// Cooldown of the trigger, instead of the one of the support gem.
    pub(super) trigger_cooldown: Option<f64>,
    /// Cooldown that the trigger gives the triggered skill (`skillData.cooldown`).
    pub(super) skill_cooldown: Option<f64>,
    /// Number of triggers that hit at the same time.
    pub(super) overlaps: Option<f64>,
    /// Another rule changes the rate at which the other skill triggers.
    pub(super) limit: Option<RateRule>,
    /// What the trigger shows in its breakdowns.
    pub(super) text: TriggerText,
}

/// Property of a trigger.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Trait {
    /// The trigger happens when the other skill is used, so it needs no hit.
    OnUse,
    /// Repeats of the other skill do not trigger.
    IgnoreRepeats,
    /// The other skill does not limit the trigger rate.
    IgnoreSourceRate,
    /// Only attacks with the weapon that grants the skill trigger it.
    SourceWeapon,
    /// The trigger does not depend on other skills (`skillFlags.globalTrigger`).
    Global,
    /// The skill is part of the trigger, and is not triggered itself
    /// (`skillFlags.skipEffectiveRate`).
    NeverTriggered,
    /// Cooldowns do not round up to server ticks.
    IgnoreTickRate,
    /// Cooldown recovery does not change the cooldown of the trigger.
    FixedCooldown,
}

/// Rule that changes the rate at which another skill triggers.
#[derive(Clone, Copy)]
pub(super) enum RateRule {
    /// A warcry exerts the attacks that trigger. The fields are the output prefixes of the timing
    /// and of the number of exerts.
    Warcry {
        timing: &'static str,
        exerts: &'static str,
    },
    /// The mana that the other skill spends.
    ManaSpent,
    /// Doom Blast.
    DoomBlast,
}

impl<'h> Rule<'h> {
    pub(super) fn new(triggered_by: TriggeredBy<'h>) -> Self {
        Self {
            triggered_by,
            name: None,
            shares: None,
            preference: Preference::Fastest,
            minimum_cost: None,
            chance: None,
            traits: Vec::new(),
            rate_cap: None,
            trigger_cooldown: None,
            skill_cooldown: None,
            overlaps: None,
            limit: None,
            text: TriggerText::default(),
        }
    }

    /// The best of the skills that `accepts` takes triggers the skill.
    pub(super) fn by_skill(accepts: impl Fn(&Candidate<'_>) -> bool + 'h) -> Self {
        Self::new(TriggeredBy::Skill(Box::new(accepts)))
    }

    /// Nothing triggers the skill, for the reason `message`, so the player casts it.
    pub(super) fn self_cast(message: &'static str) -> Self {
        Self::new(TriggeredBy::Nothing(message))
    }

    /// An event that does not depend on other skills triggers the skill.
    pub(super) fn global() -> Self {
        Self::new(TriggeredBy::Itself).with(Trait::Global)
    }

    pub(super) fn with(mut self, property: Trait) -> Self {
        self.traits.push(property);
        self
    }

    pub(super) fn has(&self, property: Trait) -> bool {
        self.traits.contains(&property)
    }

    pub(super) fn shared_with(mut self, accepts: impl Fn(&Candidate<'_>) -> bool + 'h) -> Self {
        self.shares = Some(Box::new(accepts));
        self
    }

    pub(super) const fn chance(mut self, percent: Option<f64>) -> Self {
        self.chance = percent;
        self
    }
}

/// Cooldowns of a trigger and of the skill that it triggers.
pub(super) struct Cooldowns {
    /// Cooldown of the trigger, without cooldown recovery.
    pub(super) trigger: Option<f64>,
    /// Cooldown of the triggered skill, without modifiers.
    pub(super) own: Option<f64>,
    /// Time between two triggers, rounded up to server ticks.
    pub(super) action: f64,
    /// Cooldown that modifiers add to the triggered skill.
    pub(super) added: f64,
    /// Cast time that the triggered skill adds to the cooldown of the trigger.
    pub(super) cast_time: Option<f64>,
}

/// Calculates the trigger of a rule. Returns `None` when no skill triggers the skill.
pub(super) fn calculate(
    ctx: &TriggerContext<'_, '_>,
    mut rule: Rule<'_>,
    out: &mut Poe1CalcOutput,
) -> Option<Trigger> {
    let candidates = match (&rule.triggered_by, &rule.shares) {
        (TriggeredBy::Itself, None) => &[],
        _ => ctx.candidates(),
    };
    let (packages, names): Shared = rule.shares.as_ref().map_or_default(|shares| {
        let shared = candidates.iter().filter(|candidate| shares(candidate));
        shared
            .map(|c| (c.package(ctx.skill), text::cache_name(ctx.env, &c.skill)))
            .unzip()
    });
    if rule.shares.is_some() && packages.is_empty() {
        return None;
    }
    let trigger_name = text::trigger_name(ctx, &rule);
    let Some((source, rate)) = find_source(ctx, &rule) else {
        // Upstream reports the DPS of a self-cast skill (`CalcTriggers.lua:434`).
        let message = match rule.triggered_by {
            TriggeredBy::Nothing(message) => message.to_owned(),
            _ => format!("No {trigger_name} Triggering Skill Found"),
        };
        out.skill.set_self_cast_info(message);
        return None;
    };
    out.skill.info_message = Some(text::info_message(
        ctx,
        &rule.text,
        &trigger_name,
        source.as_ref(),
    ));
    let mut source_text = out.breakdowns.is_some().then(|| {
        let rated = source
            .as_ref()
            .zip(rate)
            .map(|(source, rate)| (source.candidate.skill.skill.name.as_str(), rate));
        SourceRate::new(&rule.text, &trigger_name, rated)
    });
    if ctx.skill.stored_uses().is_some_and(|uses| uses > 1) {
        rule.traits.push(Trait::IgnoreTickRate);
    }
    let rate = match (&source, rate) {
        (Some(source), Some(rate)) => Some(source_rate::source_rate(
            ctx,
            &mut rule,
            (source, rate),
            out,
            source_text.as_mut(),
        )),
        (_, rate) => rate,
    };
    let cooldowns = cooldowns(ctx, &rule, source.as_ref(), out);
    set_cap(&rule, &cooldowns, out);
    if let Some(b) = out.breakdown() {
        text::preset_or_rate_cap(b, (ctx, &mut rule), &cooldowns, &trigger_name);
    }
    let rate = if matches!(rule.limit, Some(RateRule::DoomBlast)) {
        source_rate::doom_blast_rate(ctx, source.as_ref(), rate, source_text.as_mut())
    } else {
        rate
    };
    let effective = effective_rate(ctx, &mut rule, rate, out, source_text.as_mut());
    if let (Some(text), Some(b)) = (source_text, out.breakdown()) {
        text::effective_source_rate(
            b,
            text.finish(&rule.text, effective.unwrap_or(f64::INFINITY)),
        );
    }
    let shared = rule.shares.is_some().then_some((packages, names));
    let rates = (effective, rate.is_some());
    let triggered = triggered_rate(
        ctx,
        (&rule, source.as_ref()),
        &cooldowns,
        rates,
        shared,
        out,
    );
    out.set("SkillTriggerRate", triggered);
    for (flag, kind) in [
        ("globalTrigger", Trait::Global),
        ("skipEffectiveRate", Trait::NeverTriggered),
    ] {
        out.skill.set_flag(flag, rule.has(kind));
    }
    let cfg = source
        .as_ref()
        .map_or(ctx.cfg, |source| &source.candidate.cfg);
    let mut trigger = Trigger::at_rate(triggered, ctx.db, cfg);
    if let Some(cooldown) = rule.skill_cooldown {
        trigger
            .mods
            .push(skill_data("cooldown", ModValue::Number(cooldown)));
    }
    Some(trigger)
}

/// The skill that triggers, with its rate. `None` without one, when the rule needs one.
fn find_source<'e, 'p>(
    ctx: &TriggerContext<'e, 'p>,
    rule: &Rule<'_>,
) -> Option<(Option<Source<'e, 'p>>, Option<f64>)> {
    match &rule.triggered_by {
        TriggeredBy::Itself => Some((None, None)),
        TriggeredBy::Nothing(_) => None,
        TriggeredBy::Named(name, rate) => {
            let candidate = ctx.candidates().iter().find(|c| c.is_named(name))?;
            let out = Rc::default();
            Some((Some(Source { candidate, out }), Some(*rate)))
        }
        TriggeredBy::Skill(accepts) => {
            let attacks_with_weapon = |candidate: &Candidate<'_>| {
                !rule.has(Trait::SourceWeapon) || uses_granting_weapon(ctx, candidate)
            };
            let accepts = |c: &Candidate<'_>| accepts(c) && attacks_with_weapon(c);
            let found = ctx.find_source(&accepts, rule.preference, rule.minimum_cost);
            match found {
                Some((source, rate)) => Some((Some(source), Some(rate))),
                // Other events can trigger the skills that share a global trigger.
                None => (rule.has(Trait::Global) && rule.shares.is_some()).then_some((None, None)),
            }
        }
    }
}

/// Whether the attack uses the weapon that grants the triggered skill.
fn uses_granting_weapon(ctx: &TriggerContext<'_, '_>, candidate: &Candidate<'_>) -> bool {
    let slot = ctx.skill.group().and_then(|group| group.slot.as_deref());
    match slot {
        Some(slot) if slot.starts_with("Weapon 2") => {
            candidate.skill.off_hand_pass(ctx.env).is_some()
        }
        Some(_) => candidate.skill.is_attack(),
        None => true,
    }
}

/// Cooldowns of the trigger.
fn cooldowns(
    ctx: &TriggerContext<'_, '_>,
    rule: &Rule<'_>,
    source: Option<&Source<'_, '_>>,
    out: &mut Poe1CalcOutput,
) -> Cooldowns {
    let recovery = ctx.cooldown_recovery();
    let trigger = rule
        .trigger_cooldown
        .map(|cooldown| {
            // Cooldown recovery cancels out below.
            let factor = if rule.has(Trait::FixedCooldown) {
                recovery
            } else {
                1.0
            };
            cooldown * factor
        })
        .or_else(|| ctx.support_cooldown())
        .or_else(|| {
            let source = source?.candidate.skill.trigger_support()?;
            source.level_def()?.cooldown
        });
    let added = ctx.db.sum(ModType::Base, &["CooldownRecovery"], ctx.cfg);
    let own = rule
        .skill_cooldown
        .or_else(|| own_cooldown(ctx.skill, ctx.db, ctx.cfg));
    let cast_time = text::record_added_cast_time(ctx, out);
    let tick = |time: f64, exact: bool| {
        if exact {
            time
        } else {
            tick_round(time, ctx.env.constants.misc.server_tick_rate)
        }
    };
    let own_time = (own.unwrap_or(0.0) + added) / recovery;
    let trigger_time = (trigger.unwrap_or(0.0) + cast_time.unwrap_or(0.0)) / recovery;
    let action = ctx.cooldown_override().map_or_else(
        || {
            let trigger_time = tick(trigger_time, rule.has(Trait::FixedCooldown));
            trigger_time.max(tick(own_time, rule.has(Trait::IgnoreTickRate)))
        },
        |time| tick(time, false),
    );
    Cooldowns {
        trigger,
        own,
        action,
        added,
        cast_time,
    }
}

/// Sets the highest trigger rate. It is not set without a limit.
fn set_cap(rule: &Rule<'_>, cooldowns: &Cooldowns, out: &mut Poe1CalcOutput) {
    let cap = if cooldowns.action == 0.0 {
        rule.rate_cap
    } else {
        Some(1.0 / cooldowns.action)
    };
    if let Some(cap) = cap {
        out.set("TriggerRateCap", cap);
    }
}

/// Number of triggers per second before the cooldown (`EffectiveSourceRate`). `None` without a
/// limit.
fn effective_rate(
    ctx: &TriggerContext<'_, '_>,
    rule: &mut Rule<'_>,
    rate: Option<f64>,
    out: &mut Poe1CalcOutput,
    text: Option<&mut SourceRate>,
) -> Option<f64> {
    let vixen = matches!(rule.limit, Some(RateRule::DoomBlast))
        && ctx.env.config.text("doomBlastSource") == Some("vixen");
    let effective = match rate {
        Some(rate) if vixen => Some(source_rate::vixen_rate(ctx, rate, out, text)),
        Some(rate) if !rule.has(Trait::Global) && !rule.has(Trait::IgnoreSourceRate) => Some(rate),
        _ => {
            rule.traits.push(Trait::Global);
            out.stats.get("TriggerRateCap").copied()
        }
    };
    if let Some(effective) = effective {
        out.set("EffectiveSourceRate", effective);
    }
    effective
}

/// Trigger chance in percent, with the hit and critical strike chance of the attack that triggers.
fn trigger_chance(
    ctx: &TriggerContext<'_, '_>,
    rule: &Rule<'_>,
    source: Option<&Source<'_, '_>>,
) -> TriggerChance {
    let mut chance = TriggerChance {
        chance: 100.0,
        lines: Vec::new(),
    };
    let mut trigger = rule
        .chance
        .or_else(|| granted_trigger(ctx.env, ctx.skill).and_then(|granted| granted.chance));
    if let Some(source) = source
        && is_attack(source.candidate)
        && !rule.has(Trait::OnUse)
        && source.out.stats.contains_key("HitChance")
    {
        hand_chance(source, ("HitChance", "hit"), &mut chance);
        if ctx.data_flag("triggerOnCrit") {
            hand_chance(source, ("CritChance", "crit"), &mut chance);
            trigger = trigger
                .or_else(|| ctx.data("chanceToTriggerOnCrit"))
                .or_else(|| source.candidate.data("chanceToTriggerOnCrit"));
        }
    }
    let trigger = trigger.unwrap_or(100.0);
    if ne(trigger, 100.0) {
        chance.push(trigger, "chance to trigger");
    }
    chance.chance = chance.chance * trigger / 100.0;
    chance
}

/// Multiplies `chance` by the chance that at least one hand of an attack hits or crits. A skill
/// that hits with both weapons at once rolls for each weapon.
fn hand_chance(source: &Source<'_, '_>, (name, what): (&str, &str), chance: &mut TriggerChance) {
    let hand = |hand: &str| source.out.stats.get(&format!("{hand}.{name}")).copied();
    let candidate = source.candidate;
    let skill = &candidate.skill.skill.name;
    let double = skill_data_flag(&candidate.db, &candidate.cfg, "doubleHitsWhenDualWielding");
    let (value, label) = match (hand("MainHand"), hand("OffHand")) {
        (Some(main), Some(off)) if double => (
            1.0 - (1.0 - main / 100.0) * (1.0 - off / 100.0),
            format!("{skill} effective {what} chance for skills that hit with both weapons"),
        ),
        _ => (
            source.out.stat(name) / 100.0,
            format!("{skill} {what} chance"),
        ),
    };
    chance.chance *= value;
    if ne(value, 1.0) {
        chance.push(value * 100.0, &label);
    }
}

/// Trigger rate of the skill, which is 0 when the trigger is not triggered.
fn triggered_rate(
    ctx: &TriggerContext<'_, '_>,
    (rule, source): (&Rule<'_>, Option<&Source<'_, '_>>),
    cooldowns: &Cooldowns,
    (effective, has_rate): (Option<f64>, bool),
    shared: Option<Shared>,
    out: &mut Poe1CalcOutput,
) -> f64 {
    if effective == Some(0.0) || rule.has(Trait::NeverTriggered) {
        if let Some(b) = out.breakdown() {
            skill_rate::not_triggered(b);
        }
        return 0.0;
    }
    let chance = trigger_chance(ctx, rule, source);
    let rates = (effective, has_rate);
    skill_rate(
        ctx,
        (rule, source),
        cooldowns,
        rates,
        (&chance, shared),
        out,
    )
}

/// Trigger rate of a skill that ignores server ticks: the cap, or the source rate with the
/// overlaps of the triggers.
fn capped_rate(
    rule: &Rule<'_>,
    cooldowns: &Cooldowns,
    effective: f64,
    out: &mut Poe1CalcOutput,
) -> f64 {
    let cap = if cooldowns.action == 0.0 {
        rule.rate_cap.unwrap_or(f64::INFINITY)
    } else {
        1.0 / cooldowns.action
    };
    if let Some(b) = out.breakdown() {
        skill_rate::capped(b, (cap, effective), rule.overlaps);
    }
    cap.min(effective * rule.overlaps.unwrap_or(1.0))
}

/// Trigger rate of the skill (`SkillTriggerRate`).
fn skill_rate(
    ctx: &TriggerContext<'_, '_>,
    (rule, source): (&Rule<'_>, Option<&Source<'_, '_>>),
    cooldowns: &Cooldowns,
    (effective, has_rate): (Option<f64>, bool),
    (chance, packages): (&TriggerChance, Option<Shared>),
    out: &mut Poe1CalcOutput,
) -> f64 {
    let effective = effective.unwrap_or(f64::INFINITY);
    if packages.is_none() && rule.has(Trait::IgnoreTickRate) {
        return capped_rate(rule, cooldowns, effective, out);
    }
    if packages.is_none() && rule.has(Trait::Global) {
        return effective;
    }
    let (packages, names) = packages.unwrap_or_else(|| {
        let package = Package::new(true, ctx.skill, ctx.db, ctx.cfg);
        (vec![package], vec![text::cache_name(ctx.env, ctx.skill)])
    });
    // The activation rate of a Brand is the trigger rate.
    let trigger_cooldown = if rule.has(Trait::FixedCooldown) {
        0.0
    } else {
        cooldowns.trigger.or(cooldowns.own).unwrap_or(0.0)
    };
    let sim = rotation::simulate(
        &packages,
        effective,
        trigger_cooldown,
        chance.chance,
        ctx.env.constants.misc.server_tick_time,
    );
    let rate = sim.main_rate();
    let doubled = ctx.doubles_triggers();
    let rate = if doubled { 2.0 * rate } else { rate };
    if let Some(b) = out.breakdown() {
        let what = text::source_label(ctx, &rule.text, source, has_rate);
        let skill = Simulated {
            source: (effective, &what),
            rate,
            doubled,
            chance,
        };
        skill_rate::simulated(b, &skill, &sim.named(names));
    }
    rate
}

impl TriggerContext<'_, '_> {
    /// Calculates the skill as one that the player uses.
    pub(super) fn evaluate_untriggered(&self, pools: &Poe1CalcOutput) -> Poe1CalcOutput {
        let ctx = Self {
            waiting: super::MAX_WAITING,
            ..*self
        };
        ctx.evaluate_with(ctx.skill, &[], pools)
    }

    /// Whether an action of the player has the condition.
    pub(super) fn has_condition(&self, name: &str) -> bool {
        self.env.db.get_condition(name, &EvalConfig::default())
    }
}
