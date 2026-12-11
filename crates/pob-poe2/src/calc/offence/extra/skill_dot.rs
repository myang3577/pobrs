//! Base skill damage over time and separate Corrupting Blood outputs.

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModFlags, ModType, ModValue};

use super::super::ailments::{dmg_dot_keyword, enemy_dot_eff_mult, mod_mult};
use super::super::dot::DotPassInputs;
use crate::calc::damage::{TYPES, is_elemental};
use crate::calc::output::CalcOutput;
use crate::calc::skill::SkillSetup;

fn eval_dot_type(
    idx: usize,
    kind: &str,
    dot_cfg: &EvalConfig,
    dot_taken_cfg: &EvalConfig,
    inputs: &DotPassInputs<'_>,
) -> Option<(f64, f64)> {
    if inputs.db.flag(&[&format!("DealNo{kind}")], inputs.cfg) {
        return None;
    }
    let key = format!("{kind}Dot");
    // Upstream reads only `skillData`. Item lines that set the `DoT` of a granted skill, such as
    // Bloodbarrier, give `<kind>Dot` BASE modifiers with a `SkillId` tag instead, so only that
    // skill sums them. Do not parse other lines to untagged `<kind>Dot` modifiers.
    let base_val = inputs.setup.data.get(&key).copied().unwrap_or(0.0)
        + inputs.db.sum(ModType::Base, &[&key], inputs.cfg);
    if base_val <= 0.0 {
        return None;
    }
    let mut type_cfg = dot_cfg.clone();
    type_cfg.keyword_flags |= dmg_dot_keyword(idx);
    let eff_mult = enemy_dot_eff_mult(inputs.enemy, dot_taken_cfg, idx);
    let mut dmg_keys = vec!["Damage".to_owned(), format!("{kind}Damage")];
    if is_elemental(idx) {
        dmg_keys.push("ElementalDamage".to_owned());
    }
    let dmg_strs: Vec<&str> = dmg_keys.iter().map(String::as_str).collect();
    let scale = mod_mult(inputs.db, &type_cfg, &dmg_strs);
    let mult_key = format!("{kind}DotMultiplier");
    let dot_mult = match inputs.db.override_val(&["DotMultiplier"], &type_cfg) {
        Some(ModValue::Number(n)) => n,
        _ => inputs
            .db
            .sum(ModType::Base, &["DotMultiplier", &mult_key], &type_cfg),
    };
    let aura = if inputs.setup.types.contains("Aura") {
        mod_mult(inputs.db, &type_cfg, &["AuraEffect"])
            * mod_mult(inputs.db, inputs.cfg, &["Magnitude"])
    } else {
        1.0
    };
    Some((
        base_val * scale * (1.0 + dot_mult / 100.0) * aura * eff_mult,
        eff_mult,
    ))
}

/// Skill data that keeps a flag of the skill for its damage over time.
const DOT_FLAGS: [(&str, ModFlags); 5] = [
    ("dotIsArea", ModFlags::AREA),
    ("dotIsProjectile", ModFlags::PROJECTILE),
    ("dotIsSpell", ModFlags::SPELL),
    ("dotIsAttack", ModFlags::ATTACK),
    ("dotIsHit", ModFlags::HIT),
];

/// The flags of a skill that its damage over time has too.
pub(in crate::calc::offence) fn dot_flags(setup: &SkillSetup) -> ModFlags {
    DOT_FLAGS
        .iter()
        .filter(|(data, _)| setup.data.get(*data).is_some_and(|value| *value != 0.0))
        .fold(ModFlags::NONE, |all, (_, flag)| all | *flag)
}

fn build_dot_configs(inputs: &DotPassInputs<'_>) -> (EvalConfig, EvalConfig) {
    let mut dot_cfg = inputs.cfg.clone();
    let all = DOT_FLAGS
        .iter()
        .fold(ModFlags::NONE, |all, (_, flag)| all | *flag);
    let strip = ModFlags::from_bits(all.bits() & !dot_flags(inputs.setup).bits());
    dot_cfg.flags = ModFlags::from_bits(dot_cfg.flags.bits() & !strip.bits()) | ModFlags::DOT;
    dot_cfg.keyword_flags =
        KeywordFlags::from_bits(dot_cfg.keyword_flags.bits() & !KeywordFlags::HIT.bits());
    let mut dot_taken_cfg = dot_cfg.clone();
    dot_taken_cfg.flags = ModFlags::from_bits(dot_taken_cfg.flags.bits() & !ModFlags::SPELL.bits());
    (dot_cfg, dot_taken_cfg)
}

pub(in crate::calc::offence) struct SkillDot {
    pub total: f64,
    pub corrupting_blood: f64,
    /// DPS of the Decay that the hits inflict.
    pub decay: f64,
    pub can_stack: bool,
}

pub(in crate::calc::offence) fn generic_skill_dot(
    inputs: &DotPassInputs<'_>,
    debuff_dur_mult: f64,
    out: &mut Option<&mut CalcOutput>,
) -> SkillDot {
    let dot_cap = inputs.env.misc.dot_dps_cap;
    let (total_instance, deals_dot) = collect_instance(inputs, dot_cap, out);
    let can_stack = inputs.db.flag(&["DotCanStack"], inputs.cfg);
    let corrupting_blood = !can_stack && inputs.db.flag(&["dotIsCorruptingBlood"], inputs.cfg);
    let total_dot = if can_stack {
        (total_instance * stack_multiplier(inputs, debuff_dur_mult)).min(dot_cap)
    } else if corrupting_blood {
        0.0
    } else {
        total_instance
    };
    if let Some(o) = out.as_deref_mut() {
        record_dot(
            o,
            inputs,
            total_instance,
            total_dot,
            deals_dot,
            corrupting_blood,
        );
    }
    SkillDot {
        total: total_dot,
        corrupting_blood: if corrupting_blood {
            total_instance
        } else {
            0.0
        },
        decay: decay_dps(inputs, debuff_dur_mult, out),
        can_stack,
    }
}

/// Duration of Decay in seconds.
const DECAY_DURATION: f64 = 8.0;

/// DPS of the Decay that the hits of the skill inflict (`CalcOffence.lua:6324`).
fn decay_dps(
    inputs: &DotPassInputs<'_>,
    debuff_dur_mult: f64,
    out: &mut Option<&mut CalcOutput>,
) -> f64 {
    let Some(decay) = inputs.setup.data.get("decay") else {
        return 0.0;
    };
    if !inputs.passes.iter().any(|pass| pass.hits.can_deal[4]) {
        return 0.0;
    }
    let mut cfg = inputs.cfg.clone();
    cfg.flags = ModFlags::DOT;
    cfg.keyword_flags =
        KeywordFlags::from_bits(cfg.keyword_flags.bits() & !KeywordFlags::HIT.bits())
            | KeywordFlags::CHAOS_DOT;
    let eff_mult = enemy_dot_eff_mult(inputs.enemy, &cfg, 4);
    let untyped = EvalConfig::default();
    let dot_mult = match inputs.db.override_val(&["DotMultiplier"], &untyped) {
        Some(ModValue::Number(value)) => value,
        _ => inputs.db.sum(
            ModType::Base,
            &["DotMultiplier", "ChaosDotMultiplier"],
            &untyped,
        ),
    };
    let dps = decay
        * mod_mult(inputs.db, &cfg, &["Damage", "ChaosDamage"])
        * (1.0 + dot_mult / 100.0)
        * eff_mult;
    if let Some(out) = out.as_deref_mut() {
        out.set("DecayDPS", dps);
        out.set("DecayDuration", DECAY_DURATION * debuff_dur_mult);
        out.set("DecayEffMult", eff_mult);
    }
    dps
}

fn collect_instance(
    inputs: &DotPassInputs<'_>,
    dot_cap: f64,
    out: &mut Option<&mut CalcOutput>,
) -> (f64, bool) {
    let (dot_cfg, dot_taken_cfg) = build_dot_configs(inputs);
    let mut total_instance = 0.0;
    let mut deals_dot = false;
    for (idx, kind) in TYPES.iter().enumerate() {
        let Some((total, eff_mult)) = eval_dot_type(idx, kind, &dot_cfg, &dot_taken_cfg, inputs)
        else {
            continue;
        };
        deals_dot = true;
        total_instance = (total_instance + total).min(dot_cap);
        if let Some(o) = out.as_deref_mut() {
            o.set(&format!("{kind}Dot"), total);
            o.set(&format!("{kind}DotEffMult"), eff_mult);
        }
    }
    (total_instance, deals_dot)
}

fn stack_multiplier(inputs: &DotPassInputs<'_>, debuff_dur_mult: f64) -> f64 {
    let speed = inputs.passes.first().map_or(0.0, |p| p.speed);
    let dps_mult = inputs.passes.first().map_or(1.0, |p| p.dps_multiplier);
    let base_dur = inputs.setup.data.get("duration").copied().unwrap_or(0.0)
        + inputs
            .db
            .sum(ModType::Base, &["Duration", "PrimaryDuration"], inputs.cfg);
    let dur_mod = mod_mult(
        inputs.db,
        inputs.cfg,
        &["Duration", "PrimaryDuration", "DamagingAilmentDuration"],
    );
    let tick_rate = inputs.env.misc.server_tick_rate;
    let duration = if base_dur > 0.0 {
        let mut dur = base_dur * dur_mod;
        if inputs.setup.data.get("debuff").copied().unwrap_or(0.0) != 0.0 {
            dur *= debuff_dur_mult;
        }
        (dur * tick_rate).ceil() / tick_rate
    } else {
        0.0
    };
    speed * duration * dps_mult
}

fn record_dot(
    o: &mut CalcOutput,
    inputs: &DotPassInputs<'_>,
    total_instance: f64,
    total_dot: f64,
    deals_dot: bool,
    corrupting_blood: bool,
) {
    o.set("TotalDotInstance", total_instance);
    o.set("TotalDot", total_dot);
    let dot_section = if corrupting_blood {
        total_instance
    } else {
        total_dot
    };
    o.set("TotalDotCalcSection", dot_section);
    if corrupting_blood {
        o.set("CorruptingBloodDPS", total_instance);
    }
    if deals_dot {
        let base = if inputs.show_average {
            inputs.average_damage
        } else {
            inputs.total_dps
        };
        o.set("WithDotDPS", base + total_dot);
    }
}
