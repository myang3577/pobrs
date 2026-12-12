//! Durations, uptimes, cooldowns, and stored uses of the skill (`CalcOffence.lua:1957-2340`).

use pob_core::breakdown::lua_format::{d, f, ne};
use pob_core::breakdown::{Breakdowns, MultiChain};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::mod_lines;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::skill::SkillSetup;

/// The skill whose durations the breakdowns show.
pub(in crate::calc) struct SkillDurations<'a> {
    pub env: &'a Env<'a>,
    pub db: &'a dyn ModStore,
    pub cfg: &'a EvalConfig,
    pub setup: &'a SkillSetup,
}

/// A duration of a skill: its output, its base data, its modifiers, and its debuff data.
struct DurationKind {
    name: &'static str,
    mod_name: &'static str,
    label: &'static str,
    base_key: &'static str,
    stat: &'static str,
    debuff_key: &'static str,
}

const DURATIONS: [DurationKind; 3] = [
    DurationKind {
        name: "Duration",
        mod_name: "DurationMod",
        label: "Primary duration:",
        base_key: "duration",
        stat: "PrimaryDuration",
        debuff_key: "debuff",
    },
    DurationKind {
        name: "DurationSecondary",
        mod_name: "SecondaryDurationMod",
        label: "Secondary duration:",
        base_key: "durationSecondary",
        stat: "SecondaryDuration",
        debuff_key: "debuffSecondary",
    },
    DurationKind {
        name: "DurationTertiary",
        mod_name: "TertiaryDurationMod",
        label: "Tertiary duration:",
        base_key: "durationTertiary",
        stat: "TertiaryDuration",
        debuff_key: "debuffTertiary",
    },
];

impl SkillDurations<'_> {
    fn data(&self, key: &str) -> Option<f64> {
        self.setup.data.get(key).copied()
    }

    fn is_set(&self, key: &str) -> bool {
        self.data(key).is_some_and(|value| value != 0.0)
    }

    fn calc_mod(&self, names: &[&str]) -> f64 {
        (1.0 + self.db.sum(ModType::Inc, names, self.cfg) / 100.0) * self.db.more(names, self.cfg)
    }

    /// `debuffDurationMult`.
    fn debuff_mult(&self) -> f64 {
        if !self.env.mode.effective() {
            return 1.0;
        }
        let faster = (1.0
            + self
                .env
                .enemy_db
                .sum(ModType::Inc, &["BuffExpireFaster"], self.cfg)
                / 100.0)
            * self.env.enemy_db.more(&["BuffExpireFaster"], self.cfg);
        1.0 / faster.max(self.env.misc.buff_expiration_slow_cap)
    }
}

/// The breakdowns of the durations of the skill and of its totems, and their uptimes.
pub(in crate::calc) fn write(b: &mut Breakdowns, skill: &SkillDurations<'_>, out: &CalcOutput) {
    for kind in &DURATIONS {
        duration(b, skill, kind, out);
    }
    totem_duration(b, skill, out);
    uptimes(b, skill, out);
}

/// `breakdown[kind.name]` and the breakdown of its modifier.
fn duration(b: &mut Breakdowns, skill: &SkillDurations<'_>, kind: &DurationKind, out: &CalcOutput) {
    let mut names = vec!["Duration", kind.stat, "DamagingAilmentDuration"];
    if skill.is_set("mineDurationAppliesToSkill") {
        names.push("MineDuration");
    }
    let primary = kind.name == "Duration";
    let mod_breakdown = mod_lines(skill.db, skill.cfg, &names).map(|mut lines| {
        if !primary || skill.data("durationSecondary").is_some() {
            lines.insert(0, kind.label.to_owned());
        }
        lines
    });
    if primary && let Some(lines) = mod_breakdown.clone() {
        b.set(kind.mod_name, lines);
    }
    let base = skill.data(kind.base_key).unwrap_or(0.0)
        + skill
            .db
            .sum(ModType::Base, &["Duration", kind.stat], skill.cfg);
    let Some(total) = out.number(kind.name).filter(|total| ne(*total, base)) else {
        return;
    };
    if !primary && let Some(lines) = mod_breakdown {
        b.set(kind.mod_name, lines);
    }
    let mut lines = vec![format!("{}s ^8(base)", f(base, 2))];
    if ne(out.number("DurationMod").unwrap_or(1.0), 1.0) {
        let duration_mod = skill.calc_mod(&names).max(0.0);
        lines.push(format!("x {} ^8(duration modifier)", f(duration_mod, 4)));
    }
    let debuff = skill.debuff_mult();
    if skill.is_set(kind.debuff_key) && ne(debuff, 1.0) {
        lines.push(format!(
            "/ {} ^8(debuff expires slower/faster)",
            f(1.0 / debuff, 3)
        ));
    }
    lines.push("rounded up to nearest server tick".to_owned());
    lines.push(format!("= {}s", f(total, 3)));
    b.set(kind.name, lines);
}

/// `breakdown.TotemDurationMod` and `breakdown.TotemDuration`.
fn totem_duration(b: &mut Breakdowns, skill: &SkillDurations<'_>, out: &CalcOutput) {
    if let Some(lines) = mod_lines(skill.db, skill.cfg, &["TotemDuration"]) {
        b.set("TotemDurationMod", lines);
    }
    let base = skill.db.sum(ModType::Base, &["TotemDuration"], skill.cfg);
    let totem_mod = out.number("TotemDurationMod").unwrap_or(1.0);
    let mut lines = vec![format!("{}s ^8(base)", f(base, 2))];
    if ne(totem_mod, 1.0) {
        lines.push(format!("x {} ^8(duration modifier)", f(totem_mod, 4)));
    }
    lines.push("rounded up to nearest server tick".to_owned());
    lines.push(format!(
        "= {}s",
        f(out.number("TotemDuration").unwrap_or(0.0), 3)
    ));
    b.set("TotemDuration", lines);
}

/// `breakdown[durationType.."Uptime"]`.
fn uptimes(b: &mut Breakdowns, skill: &SkillDurations<'_>, out: &CalcOutput) {
    let cooldown = out.number("Cooldown").unwrap_or(0.0);
    let no_recovery = skill.db.flag(&["NoCooldownRecoveryInDuration"], skill.cfg);
    for kind in &DURATIONS {
        let name = format!("{}Uptime", kind.name);
        let (Some(duration), Some(uptime)) = (out.number(kind.name), out.number(&name)) else {
            continue;
        };
        let first = if no_recovery {
            format!(
                "{}s / ({}s + {}s)",
                f(duration, 2),
                f(cooldown, 2),
                f(duration, 2)
            )
        } else {
            format!("{}s / {}s", f(duration, 2), f(cooldown, 2))
        };
        b.set(name, vec![first, format!("= {}%", d(uptime))]);
    }
}

/// The cooldown of a skill: its base and recovery, and whether it rounds up to the server tick.
pub(in crate::calc) struct SkillCooldown {
    pub base: f64,
    pub rounded: bool,
}

/// `breakdown.Cooldown`, `breakdown.EffectiveCooldown`, `breakdown.StoredUses`, and
/// `breakdown.DetonationTime` (`CalcOffence.lua:1957-2000` and `2325-2340`).
pub(in crate::calc) fn cooldown(
    b: &mut Breakdowns,
    skill: &SkillDurations<'_>,
    cooldown: Option<SkillCooldown>,
    out: &CalcOutput,
) {
    let (db, cfg) = (skill.db, skill.cfg);
    if let (Some(cooldown), Some(total)) = (cooldown, out.number("Cooldown")) {
        let mut lines = vec![
            format!("{}s ^8(base)", f(cooldown.base, 2)),
            format!(
                "/ {} ^8(increased/reduced cooldown recovery)",
                f(
                    1.0 + db.sum(ModType::Inc, &["CooldownRecovery"], cfg) / 100.0,
                    2
                )
            ),
        ];
        let no_consume = db.sum(ModType::Base, &["CooldownChanceNotConsume"], cfg);
        if skill.env.config.text("cooldownMode") == Some("AVERAGE") && no_consume > 0.0 {
            let mut effective = vec!["Effective Cooldown:".to_owned()];
            effective.extend(lines.iter().cloned());
            effective.push(format!(
                "* {} ^8(effect of {}% chance to not consume cooldown)",
                f(1.0 - no_consume, 2),
                d(no_consume * 100.0)
            ));
            effective.push(format!(
                "= {}s",
                f(out.number("EffectiveCooldown").unwrap_or(total), 3)
            ));
            b.set("EffectiveCooldown", effective);
        }
        if cooldown.rounded {
            lines.push("rounded up to nearest server tick".to_owned());
        }
        lines.push(format!("= {}s", f(total, 3)));
        b.set("Cooldown", lines);
    }
    if let Some(base) = skill.data("storedUses") {
        let additional = db.sum(ModType::Base, &["AdditionalCooldownUses"], cfg);
        let plural = |count: f64| if ne(count, 1.0) { "s" } else { "" };
        let mut lines = vec![format!("{} ^8(skill use{})", d(base), plural(base))];
        if additional != 0.0 {
            let total = base + additional;
            lines.push(format!(
                "+ {} ^8(additional use{})",
                d(additional),
                plural(additional)
            ));
            lines.push(format!("= {} ^8(total use{})", d(total), plural(total)));
        }
        b.set("StoredUses", lines);
    }
    if skill.setup.types.contains("DetonatesAfterTime") {
        let base = db.sum(ModType::Base, &["DetonationTime"], cfg);
        let inc = 1.0 + db.sum(ModType::Inc, &["DetonationTime"], cfg) / 100.0;
        let more = db.more(&["DetonationTime"], cfg);
        let mut lines = Vec::new();
        MultiChain::new(Some((format!("{}s ^8(base)", f(base, 2)), base)))
            .factor(
                format!("{} ^8(increased/reduced detonation time)", f(inc, 2)),
                inc,
            )
            .factor(
                format!("{} ^8(more/less detonation time)", f(more, 2)),
                more,
            )
            .total(format!("= {}s", f(base * inc * more, 2)))
            .write(&mut lines);
        b.set("DetonationTime", lines);
    }
}
