//! The breakdowns of the pass of one weapon of an attack (`breakdown.MainHand` and
//! `breakdown.OffHand`).

use pob_core::breakdown::Breakdowns;

use crate::calc::output::Poe1CalcOutput;

/// Whether upstream writes `name` into the breakdowns of the skill (`globalBreakdown`) in the
/// passes of the weapons. Of the other breakdowns of the skill, the off hand pass repeats what the
/// main hand pass wrote.
fn written_in_passes(name: &str) -> bool {
    matches!(
        name,
        "AverageBurstDamage"
            | "ExertedAttackUptimeRatio"
            | "ExertedAttackHitEffect"
            | "IntimidatingAvgDmg"
            | "IntimidatingHitEffect"
            | "RallyingAvgDmg"
            | "RallyingHitEffect"
            | "FistOfWarUptimeRatio"
            | "AvgFistOfWarDamageEffect"
            | "SoulGainPreventionDuration"
            | "ExplosionsPerSecond"
            | "MaxExplosiveArrowFuseCalculated"
            | "BleedDPS"
            | "BleedDuration"
            | "BleedEffMult"
            | "BleedRollAverage"
            | "BleedStackPotential"
            | "BurningGroundDPS"
            | "FreezeDurationMod"
            | "IgniteDPS"
            | "IgniteDuration"
            | "IgniteEffMult"
            | "IgniteRollAverage"
            | "IgniteStackPotential"
            | "PoisonDPS"
            | "PoisonDuration"
            | "PoisonEffMult"
            | "PoisonStacks"
    ) || name.ends_with("UpTimeRatio")
        || name.ends_with("EffectMod")
        || name.starts_with("AreaOfEffect")
}

/// The prefix of the breakdowns of the pass of an attack: `MainHand.` or `OffHand.`.
#[must_use]
pub(in crate::calc) const fn prefix(off_hand: bool) -> &'static str {
    if off_hand { "OffHand." } else { "MainHand." }
}

/// Runs `pass` with the breakdowns of one weapon (`prefix`), and then adds them to the breakdowns
/// of the skill. Without a prefix, `pass` writes into the breakdowns of the skill.
pub(in crate::calc) fn weapon_pass<R>(
    out: &mut Poe1CalcOutput,
    prefix: Option<&str>,
    pass: impl FnOnce(&mut Poe1CalcOutput) -> R,
) -> R {
    let Some(prefix) =
        prefix.filter(|_| out.breakdowns.is_some() && out.skill_breakdowns.is_none())
    else {
        return pass(out);
    };
    out.skill_breakdowns = out.breakdowns.replace(Breakdowns::default());
    let result = pass(out);
    let weapon = out.breakdowns.take();
    out.breakdowns = out.skill_breakdowns.take();
    if let (Some(skill), Some(weapon)) = (out.breakdowns.as_mut(), weapon) {
        skill.extend_prefixed(prefix, weapon);
    }
    result
}

/// Adds the breakdowns of the pass of one weapon (an output of [`Poe1CalcOutput::child`]) to the
/// breakdowns of the skill, and empties them.
pub(in crate::calc) fn add_weapon(
    out: &mut Poe1CalcOutput,
    weapon: &mut Poe1CalcOutput,
    off_hand: bool,
) {
    let Some(skill) = out.skill_breakdown() else {
        return;
    };
    if let Some(own) = weapon.breakdowns.replace(Breakdowns::default()) {
        skill.extend_prefixed(prefix(off_hand), own);
    }
    if let Some(shared) = weapon.skill_breakdowns.replace(Breakdowns::default()) {
        for name in shared.names().filter(|name| written_in_passes(name)) {
            if let Some(breakdown) = shared.get(name) {
                skill.set_breakdown(name, breakdown.clone());
            }
        }
    }
}

/// Copies the breakdown `name` of a weapon pass to the breakdown `to` of the skill.
pub(in crate::calc) fn copy(b: &mut Breakdowns, from: &str, to: &str) {
    if let Some(breakdown) = b.get(from).cloned() {
        b.set_breakdown(to, breakdown);
    }
}
