//! Mirages that use the best attack of the player: Reflection of The Saviour, and Tawhoa's
//! Chosen (`CalcMirages.lua:120-285`).

use std::rc::Rc;

use pob_core::breakdown::lua_format::num;
use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModType, ModValue};

use super::super::super::skill::MainSkill;
use super::super::super::skill::player::Player;
use super::super::super::timing::tick_round;
use super::super::super::timing::triggers::sources::{Candidate, is_same_skill};
use super::super::super::timing::triggers::{own_cooldown, rotation};
use super::super::super::{SkillDetails, SkillResult, SkillUse, calculate_skill_with};
use crate::calc::breakdown::calcs::triggers;
use crate::calc::modlib::{modifier, skill_data};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;
use crate::mod_parser::weapons::WEAPON_1H;

const REFLECTION: &str = "Reflection";
const TAWHOAS_CHOSEN: &str = "Tawhoa's Chosen";

/// `infoMessage` of Reflection and of the skills that The Saviour triggers
/// (`CalcPerform.lua:1525`).
pub(in super::super::super) const SAVIOUR_TRIGGER: &str = "Triggered by a Crit from The Saviour";

/// Whether mirages use another skill instead of this one.
pub(in super::super::super) fn is_mirage_skill(skill: &MainSkill<'_>) -> bool {
    [REFLECTION, TAWHOAS_CHOSEN].contains(&skill.skill.name.as_str())
}

fn is_one_handed_sword_attack(candidate: &Candidate<'_>) -> bool {
    let sword = ModFlags::SWORD | WEAPON_1H;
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

/// The attack with the highest DPS that the mirages of `skill` can use, with its output.
fn best_attack<'c, 'p>(
    env: &Env<'_>,
    player: &'c Player<'p>,
    skill: &MainSkill<'_>,
    (reflection, waiting): (bool, u32),
) -> Option<(&'c Candidate<'p>, Rc<Poe1CalcOutput>)> {
    let mut best: Option<(&Candidate<'_>, Rc<Poe1CalcOutput>)> = None;
    for (index, candidate) in player.candidates().iter().enumerate() {
        let usable = if reflection {
            is_one_handed_sword_attack(candidate)
        } else {
            is_slam_or_strike(env, candidate)
        };
        if !usable || is_same_skill(&candidate.skill, skill) {
            continue;
        }
        let used = player.outputs((index, candidate), waiting);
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
    best
}

/// Disables a mirage skill without an attack to use (`CalcMirages.lua:160,279`).
fn disable_without_attack(reflection: bool, out: &mut Poe1CalcOutput) {
    let reason = if reflection {
        out.skill.info_message = Some(SAVIOUR_TRIGGER.to_owned());
        "No Saviour active skill found"
    } else {
        "No Tawhoa's Chosen active skill found"
    };
    out.skill.disable(Some(reason));
}

/// Calculates the attack that the mirages use. Without one, upstream disables the skill and this
/// returns `None`.
pub(in super::super::super) fn use_skill(
    env: &Env<'_>,
    player: &Player<'_>,
    skill: &MainSkill<'_>,
    (waiting, hand_tables): (u32, bool),
    out: &mut Poe1CalcOutput,
    details: SkillDetails<'_, '_>,
) -> Option<SkillResult> {
    let reflection = skill.skill.name == REFLECTION;
    let waiting = waiting + 1;
    let Some((candidate, used)) = best_attack(env, player, skill, (reflection, waiting)) else {
        disable_without_attack(reflection, out);
        return None;
    };
    let db = skill.mod_db_with_parent(env, player.db);
    let cfg = skill.config();
    let copy = candidate.skill.mirage_copy(env);
    let used_name = &copy.skill.name;
    let (message, mods) = if reflection {
        let count = saviour_count(env, &db, &cfg);
        let message = format!("{} Mirage Warriors using {used_name}", num(count));
        (message, reflection_mods(env, &db, &cfg))
    } else {
        let trigger = chosen_trigger(env, player.db, skill, (&copy, &db, &cfg), &used);
        trigger.record(out);
        let message = format!("{TAWHOAS_CHOSEN} using {used_name}");
        (message, trigger.mods(&db, &cfg))
    };
    let usage = SkillUse {
        extra_mods: &mods,
        mirage: true,
        waiting,
        hand_tables,
    };
    let result = calculate_skill_with(env, player, &copy, usage, out, details);
    out.skill.info_message = Some(message);
    Some(result)
}

fn damage(db: &dyn ModStore, cfg: &EvalConfig, name: &str, source: &str) -> Mod {
    Mod::number("Damage", ModType::More, db.sum(ModType::Base, &[name], cfg)).with_source(source)
}

/// Number of the mirage warriors of The Saviour. Two copies of one weapon give half of them.
fn saviour_count(env: &Env<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let count = db.sum(ModType::Base, &["SaviourMirageWarriorMaxCount"], cfg);
    let name = |slot: &str| env.db.state.items.get(slot).map(|item| &item.name);
    if name("Weapon 1").is_some() && name("Weapon 1") == name("Weapon 2") {
        count / 2.0
    } else {
        count
    }
}

/// Modifiers of the attacks that the mirage warriors of The Saviour use.
fn reflection_mods(env: &Env<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> Vec<Mod> {
    let count = saviour_count(env, db, cfg);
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
    /// Cooldowns of the attack and of Tawhoa's Chosen, and the cooldown recovery of the attack.
    cooldowns: (f64, f64, f64),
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
        cooldown: tick_round(triggered / recovery, env.constants.misc.server_tick_rate).max(
            tick_round(trigger / recovery, env.constants.misc.server_tick_rate),
        ),
        source_rate,
        rate: rotation::trigger_rate(
            &packages,
            source_rate,
            trigger,
            100.0,
            env.constants.misc.server_tick_time,
        ),
        cooldowns: (triggered, trigger, recovery),
    }
}

impl ChosenTrigger {
    fn record(&self, out: &mut Poe1CalcOutput) {
        out.set("TriggerRateCap", 1.0 / self.cooldown);
        out.set("EffectiveSourceRate", self.source_rate);
        out.set("SkillTriggerRate", self.rate);
        if let Some(b) = out.breakdown() {
            let lines = triggers::chosen_rate_cap(self.cooldowns, self.cooldown);
            b.set("TriggerRateCap", lines);
        }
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
