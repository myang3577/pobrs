//! Offence breakdowns of the main skill (`CalcOffence.lua`).

pub(in crate::calc) mod ailments;
pub(in crate::calc) mod average;
pub(in crate::calc) mod combine;
pub(in crate::calc) mod costs;
mod crit;
mod damage;
pub(in crate::calc) mod durations;
mod hand;
pub(in crate::calc) mod leech;
pub(in crate::calc) mod skill_kinds;
pub(in crate::calc) mod skill_types;
pub(in crate::calc) mod stun;
pub(in crate::calc) mod triggers;
pub(in crate::calc) mod warcries;

use pob_core::breakdown::lua_format::{f, ne};
use pob_core::breakdown::offence;
use pob_core::breakdown::{Breakdowns, MultiChain};

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use crate::calc::items::Weapon;
use crate::calc::offence::{HandResult, PassContext};
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

/// The breakdowns of one pass of a skill (upstream `pass.breakdown`), and those that the pass
/// writes for the whole skill (`globalBreakdown`).
#[derive(Debug, Clone, Default)]
pub(in crate::calc) struct PassBreakdowns {
    /// Breakdowns of the pass.
    pub own: Breakdowns,
    /// Breakdowns of the skill.
    pub skill: Breakdowns,
}

/// The breakdowns of one pass: the skill, or one weapon of an attack.
pub(in crate::calc) fn pass(
    ctx: &PassContext<'_>,
    weapon: Option<&Weapon>,
    hand: &HandResult,
) -> PassBreakdowns {
    let mut b = PassBreakdowns::default();
    hand::accuracy(&mut b.own, ctx, hand);
    hand::hit_chance(&mut b.own, hand);
    hand::speed(&mut b, ctx, weapon, hand);
    crit::write(&mut b.own, ctx, hand);
    damage::write(&mut b.own, ctx, weapon, hand);
    b
}

/// What the passes of a skill are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::calc) enum PassKind {
    /// The skill itself.
    Skill,
    /// The weapons of an attack.
    Weapons,
    /// The off hand only: the shield of a shield attack.
    OffHand,
}

/// How the passes of a skill combine.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct SkillPasses {
    /// What the passes are.
    pub kind: PassKind,
    /// Whether both weapons hit at once (`combinesHitsWhenDualWielding`).
    pub combines_hits: bool,
    /// Whether each weapon hits once (`doubleHitsWhenDualWielding`).
    pub double_hits: bool,
}

/// The breakdowns of the skill: those of its passes, and those of the whole skill.
pub(in crate::calc) fn skill(
    b: &mut Breakdowns,
    ctx: &PassContext<'_>,
    passes: &[HandResult],
    kind: SkillPasses,
    out: &CalcOutput,
) {
    let is_attack = kind.kind != PassKind::Skill;
    let names: &[&str] = if kind.kind == PassKind::OffHand {
        &["Off Hand"]
    } else {
        &["Main Hand", "Off Hand"]
    };
    for (hand, label) in passes.iter().zip(names) {
        let Some(own) = &hand.breakdowns else {
            continue;
        };
        let mut pass = own.own.clone();
        let label = if is_attack { *label } else { "Skill" };
        average::pass(&mut pass, ctx, hand, label);
        let prefix = if is_attack {
            format!("{}.", label.replace(' ', ""))
        } else {
            String::new()
        };
        b.extend_prefixed(&prefix, pass);
        b.extend_prefixed("", own.skill.clone());
    }
    if is_attack {
        combine::hands(b, passes, kind, out);
    }
    combine::timing(b, ctx, is_attack, out);
    if let Some(last) = passes.last() {
        let penalty = crate::calc::offence::repeat_penalty(ctx.db, &passes[0].cfg);
        average::burst(b, last, out, penalty);
    }
    let triggered = ctx.setup.data.get("triggered").is_some_and(|v| *v != 0.0);
    average::total_dps(b, out, is_attack, triggered);
}

/// Adds the factors of increased and more modifiers to `chain`.
fn scaled(chain: MultiChain, inc: f64, more: f64) -> MultiChain {
    chain
        .factor(
            format!("{} ^8(increased/reduced)", f(1.0 + inc / 100.0, 2)),
            1.0 + inc / 100.0,
        )
        .factor(format!("{} ^8(more/less)", f(more, 2)), more)
}

/// The level of the enemy, and whether the configuration sets it.
fn enemy_level_line(env: &Env) -> String {
    format!(
        "Enemy level: {}{}",
        env.enemy_level,
        if env.config.number("enemyLevel").is_some() {
            " ^8(overridden from the Configuration tab"
        } else {
            " ^8(can be overridden in the Configuration tab)"
        }
    )
}

/// Increased and more modifiers of `names` when both change them (`breakdown.mod`).
fn mod_lines(db: &dyn ModStore, cfg: &EvalConfig, names: &[&str]) -> Option<Vec<String>> {
    let inc = db.sum(ModType::Inc, names, cfg);
    let more = db.more(names, cfg);
    (inc != 0.0 && ne(more, 1.0)).then(|| offence::mod_lines(inc, more))
}
