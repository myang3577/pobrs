//! The trigger rate of a rule (`defaultTriggerHandler`).

use std::rc::Rc;

use super::rotation::{self, Package};
use super::sources::{Candidate, Preference, Source, granted_trigger};
use super::{SERVER_TICK_RATE, Trigger, TriggerContext, added_cast_time, own_cooldown};
use crate::calc::modlib::{skill_data, skill_data_flag};
use crate::calc::offence::skill_funcs::{self, SkillFunc};
use crate::calc::offence::timing::dps_multiplier;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;
use crate::calc::weapon;
use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType, ModValue};

type Accepts<'h> = Box<dyn Fn(&Candidate<'_>) -> bool + 'h>;

/// What triggers the skill.
pub(super) enum TriggeredBy<'h> {
    /// The skill itself, or an event that is not a skill.
    Itself,
    /// The best skill that the function accepts.
    Skill(Accepts<'h>),
    /// The skill with the name, at a fixed rate.
    Named(&'static str, f64),
    /// Nothing: a condition of the trigger does not hold, so the player casts the skill.
    Nothing,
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
        }
    }

    /// The best of the skills that `accepts` takes triggers the skill.
    pub(super) fn by_skill(accepts: impl Fn(&Candidate<'_>) -> bool + 'h) -> Self {
        Self::new(TriggeredBy::Skill(Box::new(accepts)))
    }

    /// Nothing triggers the skill, so the player casts it.
    pub(super) fn self_cast() -> Self {
        Self::new(TriggeredBy::Nothing)
    }

    /// An event that does not depend on other skills triggers the skill.
    pub(super) fn global() -> Self {
        Self::new(TriggeredBy::Itself).with(Trait::Global)
    }

    pub(super) fn with(mut self, property: Trait) -> Self {
        self.traits.push(property);
        self
    }

    fn has(&self, property: Trait) -> bool {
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
struct Cooldowns {
    /// Cooldown of the trigger, without cooldown recovery.
    trigger: Option<f64>,
    /// Cooldown of the triggered skill, without modifiers.
    own: Option<f64>,
    /// Time between two triggers, rounded up to server ticks.
    action: f64,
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
    let packages: Vec<Package> = rule.shares.as_ref().map_or_default(|shares| {
        let shared = candidates.iter().filter(|candidate| shares(candidate));
        shared.map(|c| c.package(ctx.skill)).collect()
    });
    if rule.shares.is_some() && packages.is_empty() {
        return None;
    }
    let Some((source, rate)) = find_source(ctx, &rule) else {
        // Upstream reports the DPS of a self-cast skill (`CalcTriggers.lua:434`).
        out.assumes_self_cast = true;
        return None;
    };
    if ctx.skill.stored_uses().is_some_and(|uses| uses > 1) {
        rule.traits.push(Trait::IgnoreTickRate);
    }
    let rate = match (&source, rate) {
        (Some(source), Some(rate)) => Some(source_rate(ctx, &mut rule, source, rate, out)),
        (_, rate) => rate,
    };
    let cooldowns = cooldowns(ctx, &rule, source.as_ref(), out);
    set_cap(&rule, &cooldowns, out);
    let rate = if matches!(rule.limit, Some(RateRule::DoomBlast)) {
        doom_blast_rate(ctx, source.as_ref(), rate)
    } else {
        rate
    };
    let effective = effective_rate(ctx, &mut rule, rate, out);
    let triggered = if effective == Some(0.0) || rule.has(Trait::NeverTriggered) {
        0.0
    } else {
        let chance = trigger_chance(ctx, &rule, source.as_ref());
        let packages = rule.shares.is_some().then_some(packages);
        skill_rate(ctx, &rule, &cooldowns, (effective, chance), packages)
    };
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
        TriggeredBy::Nothing => None,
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

/// Whether the player has a weapon in each hand.
fn dual_wields(ctx: &TriggerContext<'_, '_>) -> bool {
    ctx.env
        .item("Weapon 2")
        .and_then(|item| item.weapon.as_ref())
        .is_some_and(|weapon| weapon::type_info(&weapon.item_type).is_some())
}

/// Whether an item grants the support gem that triggers the skill.
fn is_item_support(ctx: &TriggerContext<'_, '_>) -> bool {
    ctx.skill.trigger_support().is_some_and(|support| {
        !ctx.env.data.gems.iter().any(|gem| {
            gem.granted_effect_id == support.skill.id
                || gem.secondary_granted_effect_id.as_deref() == Some(support.skill.id.as_str())
        })
    })
}

fn is_attack(candidate: &Candidate<'_>) -> bool {
    candidate.has_type("Melee") || candidate.has_type("Attack")
}

/// Number of times per second that the other skill can trigger.
fn source_rate(
    ctx: &TriggerContext<'_, '_>,
    rule: &mut Rule<'_>,
    source: &Source<'_, '_>,
    rate: f64,
    out: &Poe1CalcOutput,
) -> f64 {
    let candidate = source.candidate;
    let mut rate = rate;
    let one_weapon = (rule.has(Trait::SourceWeapon)
        && candidate.skill.off_hand_pass(ctx.env).is_some())
        || is_item_support(ctx);
    if one_weapon
        && dual_wields(ctx)
        && is_attack(candidate)
        && !candidate.data_flag("doubleHitsWhenDualWielding")
    {
        rate /= 2.0;
    }
    if let Some(multiplier) = seal_multiplier(ctx.env, candidate, out) {
        rate *= multiplier;
        rule.traits.push(Trait::IgnoreTickRate);
    }
    if rule.has(Trait::IgnoreRepeats) {
        rate /= 1.0
            + candidate
                .db
                .sum(ModType::Base, &["RepeatCount"], &candidate.cfg);
    }
    match rule.limit {
        Some(RateRule::Warcry { timing, exerts }) if candidate.has_type("Melee") => {
            warcry_rate(&source.out, timing, exerts, rate)
        }
        Some(RateRule::ManaSpent) if rate > 0.0 => mana_spent_rate(ctx, &source.out, rate, out),
        _ => rate,
    }
}

/// DPS multiplier of a spell with seals. `None` for other skills.
fn seal_multiplier(
    env: &Env<'_>,
    candidate: &Candidate<'_>,
    pools: &Poe1CalcOutput,
) -> Option<f64> {
    let Candidate { skill, db, cfg } = candidate;
    if !skill.has_type("CanRapidFire") || !db.flag(&["HasSeals"], &EvalConfig::default()) {
        return None;
    }
    let mut db = ModDB::with_parent(db);
    let mut out = Poe1CalcOutput::default();
    out.set("ActionSpeedMod", pools.stat("ActionSpeedMod"));
    skill_funcs::unleash(&mut SkillFunc {
        env,
        skill,
        db: &mut db,
        cfg,
        out: &mut out,
    });
    Some(dps_multiplier(&db, cfg))
}

/// Rate of the attacks that a warcry exerts.
fn warcry_rate(source: &Poe1CalcOutput, timing: &str, exerts: &str, rate: f64) -> f64 {
    let tick = |name: &str| ceil_to_tick(source.stat(&format!("{timing}Cry{name}")));
    let exerted = source.stat(&format!("{exerts}ExertsCount"));
    let hits = (rate * tick("Duration")).min(exerted).max(0.0);
    hits / (source.stat(&format!("{timing}CryCastTime")) + tick("Cooldown"))
}

/// Rate at which the other skill spends the mana that Manaforged Arrows needs.
fn mana_spent_rate(
    ctx: &TriggerContext<'_, '_>,
    source: &Poe1CalcOutput,
    rate: f64,
    out: &Poe1CalcOutput,
) -> f64 {
    let own = ctx.evaluate_untriggered(out).stat("ManaCostRaw");
    if own <= 0.0 {
        return rate;
    }
    let threshold = own * ctx.data("ManaForgedArrowsPercentThreshold").unwrap_or(0.0);
    let cost = source.stat("ManaCostRaw");
    if cost > 0.0 {
        rate / (threshold / cost).ceil()
    } else {
        0.0
    }
}

fn ceil_to_tick(time: f64) -> f64 {
    (time * SERVER_TICK_RATE).ceil() / SERVER_TICK_RATE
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
    let cast_time = added_cast_time(ctx.skill, ctx.db, ctx.cfg);
    if let Some(time) = cast_time {
        out.set("addsCastTime", time);
    }
    let tick = |time: f64, exact: bool| if exact { time } else { ceil_to_tick(time) };
    let own_time = (own.unwrap_or(0.0) + added) / recovery;
    let trigger_time = (trigger.unwrap_or(0.0) + cast_time.unwrap_or(0.0)) / recovery;
    let action = ctx.cooldown_override().map_or_else(
        || {
            let trigger_time = tick(trigger_time, rule.has(Trait::FixedCooldown));
            trigger_time.max(tick(own_time, rule.has(Trait::IgnoreTickRate)))
        },
        ceil_to_tick,
    );
    Cooldowns {
        trigger,
        own,
        action,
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

/// Rate at which hexes end or overlap, for Doom Blast.
fn doom_blast_rate(
    ctx: &TriggerContext<'_, '_>,
    source: Option<&Source<'_, '_>>,
    rate: Option<f64>,
) -> Option<f64> {
    let rate = rate?;
    match ctx.env.config.text("doomBlastSource") {
        Some("expiration") => {
            let expiration = 1.0 / source?.out.stat("Duration");
            Some(rate.min(expiration))
        }
        Some("hexblast") => {
            let hexblast = |c: &Candidate<'_>| c.is_named("Hexblast");
            let found = ctx.find_source(&hexblast, Preference::Fastest, None);
            Some(found.map_or(rate, |(_, hexblast)| 1.0 / (1.0 / rate + 1.0 / hexblast)))
        }
        _ => Some(rate),
    }
}

/// Number of triggers per second before the cooldown (`EffectiveSourceRate`). `None` without a
/// limit.
fn effective_rate(
    ctx: &TriggerContext<'_, '_>,
    rule: &mut Rule<'_>,
    rate: Option<f64>,
    out: &mut Poe1CalcOutput,
) -> Option<f64> {
    let vixen = matches!(rule.limit, Some(RateRule::DoomBlast))
        && ctx.env.config.text("doomBlastSource") == Some("vixen");
    let effective = match rate {
        Some(rate) if vixen => Some(vixen_rate(ctx, rate, out)),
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

/// Rate at which Vixen's Entrapment triggers the curses that replace a hex.
fn vixen_rate(ctx: &TriggerContext<'_, '_>, rate: f64, out: &mut Poe1CalcOutput) -> f64 {
    let wears_vixen = ctx.env.db.state.items.get("Gloves");
    if !wears_vixen.is_some_and(|item| item.name.contains("Vixen's Entrapment")) {
        out.set_flag("VixenModeNoVixenGlovesWarn", true);
    }
    let recovery = ctx.cooldown_recovery();
    let vixen = ctx.env.data.skill_by_id("SupportUniqueCastCurseOnCurse");
    let cooldown = vixen
        .and_then(|skill| skill.levels.first()?.cooldown)
        .unwrap_or(0.0)
        / recovery;
    out.set_flag("VixensTooMuchCastSpeedWarn", cooldown > 1.0 / rate);
    rotation::trigger_rate(&[Package::with_recovery(recovery)], rate, cooldown, 100.0)
}

/// Trigger chance in percent, with the hit and critical strike chance of the attack that triggers.
fn trigger_chance(
    ctx: &TriggerContext<'_, '_>,
    rule: &Rule<'_>,
    source: Option<&Source<'_, '_>>,
) -> f64 {
    let mut chance = 100.0;
    let mut trigger = rule
        .chance
        .or_else(|| granted_trigger(ctx.env, ctx.skill).and_then(|granted| granted.chance));
    if let Some(source) = source
        && is_attack(source.candidate)
        && !rule.has(Trait::OnUse)
        && source.out.stats.contains_key("HitChance")
    {
        chance *= hand_chance(source, "HitChance");
        if ctx.data_flag("triggerOnCrit") {
            chance *= hand_chance(source, "CritChance");
            trigger = trigger
                .or_else(|| ctx.data("chanceToTriggerOnCrit"))
                .or_else(|| source.candidate.data("chanceToTriggerOnCrit"));
        }
    }
    chance * trigger.unwrap_or(100.0) / 100.0
}

/// Chance that at least one hand of an attack hits or crits, from 0 to 1. A skill that hits with
/// both weapons at once rolls for each weapon.
fn hand_chance(source: &Source<'_, '_>, name: &str) -> f64 {
    let hand = |hand: &str| source.out.stats.get(&format!("{hand}.{name}")).copied();
    let candidate = source.candidate;
    let double = skill_data_flag(&candidate.db, &candidate.cfg, "doubleHitsWhenDualWielding");
    match (hand("MainHand"), hand("OffHand")) {
        (Some(main), Some(off)) if double => 1.0 - (1.0 - main / 100.0) * (1.0 - off / 100.0),
        _ => source.out.stat(name) / 100.0,
    }
}

/// Trigger rate of the skill (`SkillTriggerRate`).
fn skill_rate(
    ctx: &TriggerContext<'_, '_>,
    rule: &Rule<'_>,
    cooldowns: &Cooldowns,
    (effective, chance): (Option<f64>, f64),
    packages: Option<Vec<Package>>,
) -> f64 {
    let effective = effective.unwrap_or(f64::INFINITY);
    if packages.is_none() {
        if rule.has(Trait::IgnoreTickRate) {
            let cap = if cooldowns.action == 0.0 {
                rule.rate_cap.unwrap_or(f64::INFINITY)
            } else {
                1.0 / cooldowns.action
            };
            return cap.min(effective * rule.overlaps.unwrap_or(1.0));
        }
        if rule.has(Trait::Global) {
            return effective;
        }
    }
    let packages = packages.unwrap_or_else(|| vec![Package::new(true, ctx.skill, ctx.db, ctx.cfg)]);
    // The activation rate of a Brand is the trigger rate.
    let trigger_cooldown = if rule.has(Trait::FixedCooldown) {
        0.0
    } else {
        cooldowns.trigger.or(cooldowns.own).unwrap_or(0.0)
    };
    let rate = rotation::trigger_rate(&packages, effective, trigger_cooldown, chance);
    if ctx.doubles_triggers() {
        2.0 * rate
    } else {
        rate
    }
}

impl TriggerContext<'_, '_> {
    /// Calculates the skill as one that the player uses.
    fn evaluate_untriggered(&self, pools: &Poe1CalcOutput) -> Poe1CalcOutput {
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
