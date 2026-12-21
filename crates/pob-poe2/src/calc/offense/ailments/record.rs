//! The breakdowns of the ailments of the passes of a skill, in a calculation of the Calcs tab.

use pob_core::breakdown::Breakdowns;

use super::non_damaging::NonDamagingAilments;
use super::{AilmentEnv, DamagingAilmentOut};
use crate::calc::breakdown::calcs::offense::ailments::{
    AilmentPass, AilmentSkill, HandAilment, chilling_area, combine_hands, damaging, non_damaging,
};
use crate::calc::offense::HandResult;
use crate::calc::output::CalcOutput;

/// The damaging ailments in the order that upstream calculates them.
const DAMAGING: [&str; 3] = ["Bleed", "Poison", "Ignite"];

/// Writes the ailment breakdowns of each pass of a skill.
pub(in crate::calc::offense) struct AilmentBreakdowns<'a> {
    skill: AilmentSkill<'a>,
    b: Breakdowns,
    /// Labels of the passes of an attack.
    labels: Option<&'static [&'static str]>,
    /// The damaging ailments of each hand of an attack, for `combineStat`.
    hands: Vec<[Option<HandAilment>; 3]>,
    /// `<Ailment>StacksMax` of the last pass that inflicts each damaging ailment.
    stacks_max: [f64; 3],
}

impl<'a> AilmentBreakdowns<'a> {
    /// The writer of the breakdowns, when the calculation makes them.
    pub(in crate::calc::offense) fn new(
        ctx: &AilmentEnv<'a>,
        out: &mut CalcOutput,
        (is_attack, shield_attack): (bool, bool),
    ) -> Option<Self> {
        let b = out.breakdowns.take()?;
        let number = |name: &str| out.number(name);
        let skill = AilmentSkill {
            env: ctx.env,
            enemy: ctx.enemy,
            crits_only: ctx.ailment_mode_crit,
            threshold: ctx.enemy_threshold,
            triggered_on_death: ctx
                .setup
                .data
                .get("triggeredOnDeath")
                .is_some_and(|value| *value != 0.0),
            gas_cloud_poison: ctx.setup.skill_flags.contains("gasCloudPoison"),
            speed: number("HitSpeed")
                .or_else(|| number("Speed"))
                .unwrap_or(0.0),
            hit_time: number("HitTime"),
            shock: (
                number("MaximumShock"),
                number("CurrentShock").unwrap_or(0.0),
            ),
            chill: (
                number("MaximumChill"),
                number("CurrentChill").unwrap_or(0.0),
            ),
            debuff_duration_mult: ctx.debuff_dur_mult,
        };
        let labels: &'static [&'static str] = if shield_attack {
            &["Off Hand"]
        } else {
            &["Main Hand", "Off Hand"]
        };
        Some(Self {
            skill,
            b,
            labels: is_attack.then_some(labels),
            hands: Vec::new(),
            stacks_max: [1.0; 3],
        })
    }

    /// Writes the breakdowns of the pass `index`.
    pub(in crate::calc::offense) fn pass(
        &mut self,
        index: usize,
        hand: &HandResult,
        damaging_ailments: &[(&str, DamagingAilmentOut)],
        non_damaging_ailments: &NonDamagingAilments,
    ) {
        let label = self.labels.and_then(|labels| labels.get(index).copied());
        let prefix = label.map(|label| format!("{}.", label.replace(' ', "")));
        let pass = AilmentPass {
            label,
            prefix: prefix.as_deref().unwrap_or_default(),
            hand,
        };
        let mut hand_ailments = [None; 3];
        for (name, ailment) in damaging_ailments {
            damaging(&mut self.b, &self.skill, &pass, name, ailment);
            if let Some(slot) = DAMAGING.iter().position(|n| n == name) {
                self.stacks_max[slot] = ailment.stacks_max;
                hand_ailments[slot] = (ailment.base_dps > 0.0).then(|| HandAilment {
                    dps: ailment.dps,
                    chance: ailment.chance,
                    hit_chance: hand.hit_chance,
                    damage: ailment.can_stack.then_some(ailment.dps * ailment.duration),
                });
            }
        }
        if let Some(area) = non_damaging_ailments.chill_area {
            chilling_area(&mut self.b, &pass, area);
        }
        for (name, parts) in [
            ("Shock", &non_damaging_ailments.shock),
            ("Chill", &non_damaging_ailments.chill),
        ] {
            if let Some(parts) = parts {
                non_damaging(&mut self.b, &self.skill, &pass, name, parts);
            }
        }
        self.hands.push(hand_ailments);
    }

    /// Combines the hands of an attack with both weapons, and puts the breakdowns in `out`.
    pub(in crate::calc::offense) fn finish(mut self, out: &mut CalcOutput) {
        if let [main, off] = self.hands.as_slice() {
            for (slot, name) in DAMAGING.iter().enumerate() {
                if let (Some(main), Some(off)) = (&main[slot], &off[slot]) {
                    combine_hands(&mut self.b, name, (main, off), self.stacks_max[slot]);
                }
            }
        }
        out.breakdowns = Some(self.b);
    }
}
