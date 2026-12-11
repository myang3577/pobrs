//! Mirages that use the best attack of the player: Reflection of The Saviour, and Tawhoa's
//! Chosen (`CalcMirages.lua:120-285`).

use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModType, ModValue};

use super::super::super::skill::MainSkill;
use super::super::super::timing::tick_round;
use super::super::super::timing::triggers::sources::{Candidate, candidates, is_same_skill};
use super::super::super::timing::triggers::{own_cooldown, rotation};
use super::super::super::{SkillResult, SkillUse, calculate_skill_with, seed_offence_pools};
use crate::calc::modlib::{modifier, skill_data};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;
use crate::mod_parser::spec::WEAPON_1H;

const REFLECTION: &str = "Reflection";
const TAWHOAS_CHOSEN: &str = "Tawhoa's Chosen";

/// Whether mirages use another skill instead of this one.
pub(in super::super::super) fn is_mirage_skill(skill: &MainSkill<'_>) -> bool {
    [REFLECTION, TAWHOAS_CHOSEN].contains(&skill.skill.name.as_str())
}

fn is_one_handed_sword_attack(candidate: &Candidate<'_>) -> bool {
    let sword = ModFlags::SWORD | ModFlags::from_bits(WEAPON_1H);
    candidate.skill.has_type("Attack")
        && !candidate.skill.has_type("Totem")
        && !candidate.skill.has_type("SummonsTotem")
        && candidate.cfg.flags.contains(sword)
}

fn is_slam_or_strike(env: &Env<'_>, candidate: &Candidate<'_>) -> bool {
    let has = |name: &str| candidate.skill.has_type(name);
    has("Attack")
        && (has("Slam") || has("Melee"))
        && !["Vaal", "Totem", "SummonsTotem"]
            .iter()
            .any(|name| has(name))
        && !candidate.is_triggered(env)
}

/// Calculates the attack that the mirages use. Returns `None` without one.
pub(in super::super::super) fn use_skill(
    env: &Env<'_>,
    player_db: &dyn ModStore,
    skill: &MainSkill<'_>,
    waiting: u32,
    out: &mut Poe1CalcOutput,
) -> Option<SkillResult> {
    let reflection = skill.skill.name == REFLECTION;
    let usage = SkillUse {
        waiting: waiting + 1,
        ..SkillUse::default()
    };
    let skills = candidates(env, player_db);
    let mut best: Option<(&Candidate<'_>, Poe1CalcOutput)> = None;
    for candidate in &skills {
        let usable = if reflection {
            is_one_handed_sword_attack(candidate)
        } else {
            is_slam_or_strike(env, candidate)
        };
        if !usable || is_same_skill(&candidate.skill, skill) {
            continue;
        }
        let mut used = Poe1CalcOutput::default();
        seed_offence_pools(&mut used, out);
        calculate_skill_with(env, player_db, &candidate.skill, usage, &mut used, None);
        let crits = !reflection || used.stat("CritChance") > 0.0;
        let dps = used.stat("TotalDPS");
        if crits
            && best
                .as_ref()
                .is_none_or(|(_, out)| dps > out.stat("TotalDPS"))
        {
            best = Some((candidate, used));
        }
    }
    let (candidate, used) = best?;
    let db = skill.mod_db_with_parent(env, player_db);
    let cfg = skill.config();
    let copy = candidate.skill.mirage_copy(env);
    let mods = if reflection {
        reflection_mods(env, &db, &cfg)
    } else {
        let trigger = chosen_trigger(env, player_db, skill, (&copy, &db, &cfg), &used);
        trigger.record(out);
        trigger.mods(&db, &cfg)
    };
    let usage = SkillUse {
        extra_mods: &mods,
        mirage: true,
        ..usage
    };
    Some(calculate_skill_with(
        env, player_db, &copy, usage, out, None,
    ))
}

fn damage(db: &dyn ModStore, cfg: &EvalConfig, name: &str, source: &str) -> Mod {
    Mod::number("Damage", ModType::More, db.sum(ModType::Base, &[name], cfg)).with_source(source)
}

/// Modifiers of the attacks that the mirage warriors of The Saviour use.
fn reflection_mods(env: &Env<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> Vec<Mod> {
    let mut count = db.sum(ModType::Base, &["SaviourMirageWarriorMaxCount"], cfg);
    let name = |slot: &str| env.db.state.items.get(slot).map(|item| &item.name);
    if name("Weapon 1").is_some() && name("Weapon 1") == name("Weapon 2") {
        count /= 2.0;
    }
    vec![
        damage(db, cfg, "SaviourMirageWarriorLessDamage", "The Saviour"),
        Mod::number("QuantityMultiplier", ModType::Base, count)
            .with_source("The Saviour Mirage Warriors"),
        Mod::flag("HasNoCost").with_source("Used by mirage"),
    ]
}

/// Trigger rate of the attacks that Tawhoa's Chosen uses.
struct ChosenTrigger {
    /// Time between two attacks.
    cooldown: f64,
    /// Rate of the attack that triggers it.
    source_rate: f64,
    rate: f64,
}

fn chosen_trigger(
    env: &Env<'_>,
    player_db: &dyn ModStore,
    skill: &MainSkill<'_>,
    (copy, db, cfg): (&MainSkill<'_>, &dyn ModStore, &EvalConfig),
    used: &Poe1CalcOutput,
) -> ChosenTrigger {
    let copy_db = copy.mod_db_with_parent(env, player_db);
    let copy_cfg = copy.config();
    let recovery = modifier(&copy_db, &copy_cfg, &["CooldownRecovery"]);
    let triggered = own_cooldown(copy, &copy_db, &copy_cfg).unwrap_or(0.0);
    let trigger = own_cooldown(skill, db, cfg).unwrap_or(0.0);
    let source_rate = used.stat("Speed");
    let packages = [rotation::Package::with_cooldown(triggered, recovery)];
    ChosenTrigger {
        cooldown: tick_round(triggered / recovery).max(tick_round(trigger / recovery)),
        source_rate,
        rate: rotation::trigger_rate(&packages, source_rate, trigger, 100.0),
    }
}

impl ChosenTrigger {
    fn record(&self, out: &mut Poe1CalcOutput) {
        out.set("TriggerRateCap", 1.0 / self.cooldown);
        out.set("EffectiveSourceRate", self.source_rate);
        out.set("SkillTriggerRate", self.rate);
    }

    fn mods(&self, db: &dyn ModStore, cfg: &EvalConfig) -> Vec<Mod> {
        vec![
            damage(
                db,
                cfg,
                "ChieftainMirageChieftainMoreDamage",
                TAWHOAS_CHOSEN,
            ),
            skill_data("triggered", ModValue::Bool(true)),
            skill_data("triggerRate", ModValue::Number(self.rate)),
            Mod::flag("HasNoCost").with_source("Used by Tawhoa's Chosen"),
        ]
    }
}
