//! Breakdowns of the rates of triggered skills (`CalcTriggers.lua`): skills that other skills
//! trigger (`defaultTriggerHandler`) and skills in meta gems ([`energy`]).

pub(in crate::calc) mod energy;

use pob_core::breakdown::lua_format::{d, f, ne};

/// The cooldown of a triggered skill (`calcSkillCooldown`), for `breakdown.TriggerRateCap`.
pub(in crate::calc) struct CooldownText<'a> {
    /// Name of the triggered skill.
    pub trigger_name: &'a str,
    /// Override of the cooldown.
    pub override_value: Option<f64>,
    /// Cooldown of the skill (`skillData.cooldown`).
    pub base: Option<f64>,
    /// Added cooldown.
    pub added: f64,
    /// Seconds of cooldown from Temporalis.
    pub temporalis: f64,
    /// Increased and more cooldown recovery, as a factor.
    pub recovery: f64,
    /// Cooldown before it rounds up to the server tick. 0 without a cooldown.
    pub adjusted: f64,
    /// Cooldown that the trigger uses.
    pub cooldown: f64,
    /// Whether the skill ignores the server tick (`skillData.ignoresTickRate`).
    pub ignores_tick_rate: bool,
    /// Seconds of one server tick.
    pub tick_time: f64,
    /// Chance in the range 0 to 1 to not consume the cooldown.
    pub keeps_cooldown: f64,
    /// Highest trigger rate that the cooldown allows.
    pub cap: f64,
}

/// `breakdown.TriggerRateCap` (`CalcTriggers.lua:776-819`).
pub(in crate::calc) fn rate_cap(c: &CooldownText<'_>) -> Vec<String> {
    let mut lines = cooldown_lines(c);
    lines.push(String::new());
    if !c.ignores_tick_rate && c.adjusted != 0.0 {
        lines.push(format!(
            "{} ^8(adjusted for server tick rate)",
            f(c.cooldown, 3)
        ));
        lines.extend(c.override_value.is_none().then(|| breakpoint(c)).flatten());
        lines.push(String::new());
    }
    if c.base.is_none() && c.override_value.is_none() {
        lines.push("Assuming cast on every kill/attack/hit".to_owned());
    } else {
        lines.push("Trigger rate:".to_owned());
        lines.push(if c.keeps_cooldown > 0.0 {
            format!(
                "1 / ({} * {}) ^8({}% chance to not consume cooldown)",
                f(c.cooldown, 3),
                f(1.0 - c.keeps_cooldown, 2),
                d(c.keeps_cooldown * 100.0)
            )
        } else {
            format!("1 / {}", f(c.cooldown, 3))
        });
        lines.push(format!("= {} ^8per second", f(c.cap, 2)));
    }
    lines
}

/// The lines of the cooldown of the triggered skill, before the server tick.
fn cooldown_lines(c: &CooldownText<'_>) -> Vec<String> {
    let name = c.trigger_name;
    let no_cooldown = format!("{name} has no base cooldown or cooldown override");
    if let Some(value) = c.override_value {
        return vec![format!(
            "{} ^8(hard override of cooldown of {name})",
            f(value, 2)
        )];
    }
    if c.adjusted == 0.0 {
        return vec![no_cooldown];
    }
    let mut lines = vec![c.base.map_or(no_cooldown, |base| {
        format!("{} ^8(base cooldown of triggered skill)", f(base, 2))
    })];
    if c.added != 0.0 {
        lines.push(format!("+ {} ^8(flat added cooldown)", f(c.added, 2)));
    }
    if c.temporalis != 0.0 {
        lines.push(format!(
            "+ {} ^8(seconds to cooldown, minimum 0.1s)",
            f(c.temporalis, 2)
        ));
    }
    lines.push(format!(
        "/ {} ^8(increased/reduced cooldown recovery)",
        f(c.recovery, 2)
    ));
    lines.push(format!(
        "= {} ^8(final cooldown of triggered skill)",
        f(c.adjusted, 4)
    ));
    lines
}

/// The extra cooldown recovery that reaches the next server tick, when the cooldown is over one.
fn breakpoint(c: &CooldownText<'_>) -> Option<String> {
    let unmodified = c.base.unwrap_or(0.0) + c.added + c.temporalis;
    let over = c.adjusted - (c.cooldown - c.tick_time);
    (over < unmodified).then(|| {
        let needed = unmodified / (unmodified - over - (unmodified - c.adjusted));
        let extra = ((needed - 1.0) * 100.0).ceil() - (c.recovery - 1.0) * 100.0;
        format!(
            "^8(extra ICDR of {}% would reach next breakpoint)",
            d(extra)
        )
    })
}

/// The source of a trigger, for `breakdown.EffectiveSourceRate`.
pub(in crate::calc) struct SourceText<'a> {
    /// Name of the source skill.
    pub name: &'a str,
    /// Whether the source is a spell.
    pub spell: bool,
    /// Uses or hits of the source per second.
    pub rate: f64,
    /// `config.assumingEveryHitKills`.
    pub every_hit_kills: bool,
    /// `config.triggerOnUse`.
    pub on_use: bool,
}

/// `breakdown.EffectiveSourceRate` (`CalcTriggers.lua:823-834`).
pub(in crate::calc) fn source_rate(source: &SourceText<'_>) -> Vec<String> {
    let mut lines = Vec::new();
    if source.every_hit_kills {
        lines.push(
            if source.on_use {
                "Assuming every use kills"
            } else {
                "Assuming every attack kills"
            }
            .to_owned(),
        );
    }
    let kind = if source.spell {
        "cast rate"
    } else {
        "attack rate"
    };
    lines.push(format!("{} ^8({} {kind})", f(source.rate, 2), source.name));
    lines.push(format!("= {} ^8(Effective source rate)", f(source.rate, 2)));
    lines
}

/// The chance that one use or hit of the source triggers the skill, with the lines of each factor
/// (`triggerChanceBreakdown`).
#[derive(Debug, Clone, Default)]
pub(in crate::calc) struct TriggerChance {
    /// Chance in percent.
    pub chance: f64,
    /// `x <chance>% ^8(<what>)` of each factor.
    pub lines: Vec<String>,
}

impl TriggerChance {
    /// Multiplies the chance by `chance` percent, which `what` gives.
    pub(in crate::calc) fn apply(&mut self, chance: f64, what: impl FnOnce() -> String) {
        self.chance *= chance / 100.0;
        self.lines
            .push(format!("x {}% ^8({})", f(chance, 2), what()));
    }
}

/// The trigger rate of a skill that another skill triggers, for `breakdown.SkillTriggerRate`.
pub(in crate::calc) struct SkillRateText<'a> {
    /// Uses or hits of the source per second.
    pub source_rate: f64,
    pub chance: &'a TriggerChance,
    /// Whether the skill ignores the server tick, so the cap limits the rate.
    pub ignores_tick_rate: bool,
    /// Highest trigger rate that the cooldown allows.
    pub cap: f64,
    /// Trigger rate before the share of the selected effect.
    pub rate: f64,
    /// Share of the triggers that use the selected effect, and what it is.
    pub share: Option<(f64, String)>,
}

/// `breakdown.SkillTriggerRate` (`CalcTriggers.lua:836-920`).
pub(in crate::calc) fn skill_rate(s: &SkillRateText<'_>) -> Vec<String> {
    if s.source_rate == 0.0 {
        return vec!["The trigger needs to be triggered for any skill to be triggered.".to_owned()];
    }
    let chance = s.chance;
    let base = "100% ^8(Base chance)".to_owned();
    let mut lines = Vec::new();
    if chance.chance <= 0.0 {
        lines.push(base);
        lines.extend(chance.lines.iter().cloned());
        lines.push("= 0% ^8(Effective chance to trigger)".to_owned());
    } else if s.ignores_tick_rate {
        lines.push(format!(
            "min({}, {} * {}%)",
            f(s.cap, 2),
            f(s.source_rate, 2),
            f(chance.chance, 2)
        ));
    } else {
        if ne(chance.chance, 100.0) {
            lines.push(base);
            lines.extend(chance.lines.iter().cloned());
            lines.push(format!(
                "= {}% ^8(Effective chance to trigger)",
                f(chance.chance, 2)
            ));
            lines.push(String::new());
        }
        lines.push(format!("{} ^8(Effective source rate)", f(s.source_rate, 2)));
        lines.push(format!(
            "/ {} ^8(Estimated impact of cooldown alignment and trigger chance)",
            f((s.source_rate / s.rate).max(1.0), 2)
        ));
        lines.push(format!("= {} ^8per second", f(s.rate, 2)));
    }
    if let Some((share, what)) = s.share.as_ref().filter(|(share, _)| ne(*share, 1.0)) {
        lines.push(format!("x {}% ^8({what})", f(share * 100.0, 2)));
        lines.push(format!("= {} ^8per second", f(s.rate * share, 2)));
    }
    lines
}

/// `breakdown.TriggerOverlaps`: triggers of a skill that keeps hitting for its duration
/// (`CalcOffence.lua:4219-4229`).
pub(in crate::calc) fn overlaps(rate: f64, duration: f64, overlaps: f64) -> Vec<String> {
    vec![
        format!("{} ^8(trigger rate)", f(rate, 2)),
        format!("x {}s ^8(duration)", f(duration, 2)),
        format!("= {} ^8(average active at once)", f(overlaps, 2)),
    ]
}
