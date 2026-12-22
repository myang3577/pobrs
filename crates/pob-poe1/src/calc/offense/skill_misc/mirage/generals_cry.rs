//! Attacks that the mirages of General's Cry use (`CalcMirages.lua:345-440`).

use pob_core::breakdown::lua_format::num;
use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType, ModValue};

use super::super::super::skill::MainSkill;
use super::super::super::skill::player::Player;
use super::super::super::timing::calc_cooldown;
use super::super::super::{SkillDetails, SkillUse, calculate_skill_with, seed_offense_pools};
use super::super::enabled_skills_where;
use crate::calc::modlib::skill_data;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const NAME: &str = "General's Cry";

/// Modifiers of exerted attacks, and the modifiers that they give to the mirages.
const EXERT_MODS: [(&str, ModType, &str); 5] = [
    ("ExertIncrease", ModType::Inc, "Damage"),
    ("ExertIncrease", ModType::More, "Damage"),
    ("ExertAttackIncrease", ModType::More, "Damage"),
    ("OverexertionExertAverageIncrease", ModType::More, "Damage"),
    (
        "ExertDoubleDamageChance",
        ModType::Base,
        "DoubleDamageChance",
    ),
];

/// Whether the mirages use the skill instead of the player.
pub(in super::super::super) fn is_only_used_by_mirages(skill: &MainSkill<'_>) -> bool {
    skill.is_supported_by("GeneralsCrySupport")
}

/// Modifiers of an attack that the mirages use instead of the player. Sets the messages of the
/// skill in `out`, which also has the pools of the player.
pub(in super::super::super) fn exclusive_mods(
    env: &Env<'_>,
    (player, skill): (&Player<'_>, &MainSkill<'_>),
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> Vec<Mod> {
    let slot = |skill: &MainSkill<'_>| skill.group().and_then(|group| group.slot.clone());
    let warcry = enabled_skills_where(env, |skill| skill.name == NAME)
        .find(|(warcry, _)| slot(warcry) == slot(skill));
    let Some((warcry, _)) = warcry else {
        return Vec::new();
    };
    let (warcry_db, warcry_cfg) = (warcry.mod_db(env), warcry.config());
    let mut mods: Vec<Mod> = warcry_db
        .tabulate(
            Some(ModType::Base),
            &["GeneralsCryDoubleMaxCount"],
            &warcry_cfg,
        )
        .into_iter()
        .map(|entry| renamed(entry.source_mod, "QuantityMultiplier"))
        .collect();
    let count: f64 = mods.iter().filter_map(|m| m.value.as_number()).sum();
    // 0.3 seconds for the first mirage and 0.2 seconds for each other one.
    let mut spawn_time = 0.3 + 0.2 * count;
    if skill.has_type("Channel") {
        spawn_time += 1.0;
    } else {
        mods.push(skill_data("hitTimeOverride", ModValue::Number(1.0)));
    }
    let spawn_time = (spawn_time * 100.0 + 0.5).floor() / 100.0;
    let cooldown = calc_cooldown(
        &warcry,
        &warcry_db,
        &warcry_cfg,
        env.constants.misc.server_tick_rate,
    )
    .unwrap_or(1.0);
    let cooldown = cooldown.max(attack_time(env, player, skill, out));
    mods.push(
        Mod::number("DPS", ModType::More, (1.0 / cooldown - 1.0) * 100.0)
            .with_source("General's Cry Cooldown"),
    );
    mods.push(Mod::flag("HasNoCost").with_source("Used by mirage"));
    for (name, kind, target) in EXERT_MODS {
        for entry in db.tabulate(Some(kind), &[name], cfg) {
            mods.push(renamed(entry.source_mod, target));
        }
    }
    let count = num(count);
    let name = &skill.skill.name;
    out.skill.info_message = Some(format!("{count} GC Mirages using {name}"));
    out.skill.info_message2 = Some(format!(
        "{}s for {count} Mirages to finish Attacking",
        num(spawn_time)
    ));
    mods
}

fn renamed(mut m: Mod, name: &str) -> Mod {
    name.clone_into(&mut m.name);
    m
}

/// Time of one use of the attack by the player.
fn attack_time(
    env: &Env<'_>,
    player: &Player<'_>,
    skill: &MainSkill<'_>,
    pools: &Poe1CalcOutput,
) -> f64 {
    let mut out = Poe1CalcOutput::default();
    seed_offense_pools(&mut out, pools);
    let usage = SkillUse {
        mirage: true,
        ..SkillUse::default()
    };
    calculate_skill_with(env, player, skill, usage, &mut out, SkillDetails::default());
    let hit_time = out.stats.get("HitTime").copied();
    hit_time.unwrap_or_else(|| out.stat("Time"))
}
