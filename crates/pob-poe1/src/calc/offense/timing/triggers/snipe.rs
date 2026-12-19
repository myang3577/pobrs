//! Skills that Snipe triggers, and Snipe itself (`["snipe"]` in `CalcTriggers.lua`).

use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModTag, ModType, ModValue};

use super::sources::{Candidate, is_same_skill, same_slot};
use super::{Trigger, TriggerContext, engine};
use crate::calc::modlib::skill_data;
use crate::calc::output::Poe1CalcOutput;

const SNIPE: &str = "Snipe";

/// The first stage takes half as long as the others.
const FIRST_STAGE: f64 = 0.5;

/// Damage modifiers of the Snipe stages.
fn stage_damage(ctx: &TriggerContext<'_, '_>, stages: f64) -> Vec<Mod> {
    let per_stage = |name: &str, flags: ModFlags| {
        let more = ctx.db.sum(ModType::Base, &[name], ctx.cfg);
        Mod::number("Damage", ModType::More, more)
            .with_source(SNIPE)
            .with_flags(flags)
            .with_tag(ModTag::multiplier("SnipeStages"))
    };
    vec![
        Mod::number("Multiplier:SnipeStages", ModType::Base, stages).with_source(SNIPE),
        per_stage("snipeHitMulti", ModFlags::HIT),
        per_stage("snipeAilmentMulti", ModFlags::AILMENT),
    ]
}

fn hit_time(stages: f64) -> Mod {
    skill_data("hitTimeMultiplier", ModValue::Number(stages - FIRST_STAGE))
}

pub(super) fn calculate(ctx: &TriggerContext<'_, '_>, out: &mut Poe1CalcOutput) -> Option<Trigger> {
    let global = EvalConfig::default();
    let limit = |name: &str| ctx.env.db.sum(ModType::Base, &[name], &global);
    let stages = limit("Multiplier:SnipeStage").min(limit("Multiplier:SnipeStagesMax"));
    let candidates = ctx.candidates();
    let triggered: Vec<&Candidate<'_>> = candidates
        .iter()
        .filter(|c| c.data_flag("triggeredBySnipe") && same_slot(&c.skill, ctx.skill))
        .collect();
    if ctx.skill.skill.name == SNIPE {
        return Some(snipe(ctx, stages, !triggered.is_empty()));
    }
    let index = triggered
        .iter()
        .position(|c| is_same_skill(&c.skill, ctx.skill))?;
    let needed = u32::try_from(index + 1).map_or(f64::INFINITY, f64::from);
    if needed > stages {
        // `CalcTriggers.lua:1495`
        out.skill
            .set_self_cast_info("Not enough Snipe stages to trigger this skill");
        return None;
    }
    let source = candidates
        .iter()
        .find(|c| c.is_named(SNIPE) && same_slot(&c.skill, ctx.skill))?;
    let snipe = ctx.evaluate_with(&source.skill, &[hit_time(stages)], out);
    let channel_time = snipe.stat("HitTime");
    out.set("ChannelTimeToTrigger", channel_time);
    let rule = engine::Rule::new(engine::TriggeredBy::Named(SNIPE, snipe.stat("HitSpeed")));
    let mut trigger = engine::calculate(ctx, rule, out)?;
    trigger.mods.extend(stage_damage(ctx, stages));
    trigger.name = Some(ctx.default_name());
    Some(trigger)
}

/// Snipe deals no damage itself when it triggers other skills.
fn snipe(ctx: &TriggerContext<'_, '_>, stages: f64, triggers: bool) -> Trigger {
    // Snipe that another skill evaluates has its hit time already.
    let mut mods = if ctx.data("hitTimeMultiplier").is_some() {
        Vec::new()
    } else {
        vec![hit_time(stages.max(1.0))]
    };
    if triggers {
        for kind in ["Lightning", "Cold", "Fire", "Chaos", "Physical"] {
            mods.push(Mod::flag(&format!("DealNo{kind}")).with_source(SNIPE));
        }
    } else {
        mods.extend(stage_damage(ctx, stages));
    }
    Trigger {
        mods,
        ..Trigger::default()
    }
}
