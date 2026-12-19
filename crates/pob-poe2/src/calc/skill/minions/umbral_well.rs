//! Umbral Well of the Abyssal Lich: skeletal minions deal no damage, and each one gives the player
//! an Umbral Soul (`CalcPerform.lua:1431-1460`).

use pob_core::build_xml::{BuildDocument, SkillCount};
use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModType};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;

use super::kind::{MinionKind, minion_kind};
use crate::calc::offense::{ResolvedSkill, resolve_skill};
use crate::calc::setup::Env;
use crate::calc::skill::{enabled_groups, group_active_skills};

/// Stats that the Umbral Soul of the skill `summon` increases.
fn soul_stats(summon: &str) -> &'static [(&'static str, ModFlags)] {
    match summon {
        "SummonSkeletalWarriorsPlayer" => &[("Damage", ModFlags::ATTACK)],
        "SummonSkeletalSnipersPlayer" => &[("ProjectileSpeed", ModFlags::NONE)],
        "SummonSkeletalClericsPlayer" => &[("EnergyShieldRecharge", ModFlags::NONE)],
        "SummonSkeletalArsonistsPlayer" => &[("AreaOfEffect", ModFlags::NONE)],
        "SummonSkeletalStormMagesPlayer" => &[("Damage", ModFlags::SPELL)],
        "SummonSkeletalFrostMagesPlayer" => &[("EnergyShield", ModFlags::NONE)],
        "SummonSkeletalBrutesPlayer" => &[("EnemyHeavyStunBuildup", ModFlags::NONE)],
        "SummonSkeletalReaversPlayer" => &[
            ("Speed", ModFlags::NONE),
            ("WarcrySpeed", ModFlags::NONE),
            ("TotemPlacementSpeed", ModFlags::NONE),
            ("ReloadSpeed", ModFlags::NONE),
        ],
        _ => &[],
    }
}

/// Effect of one Umbral Soul in percent. `None` when Umbral Well does not replace the minion.
pub(super) fn soul_effect(
    player: &Env,
    kind: &MinionKind<'_>,
    summon: &ResolvedSkill,
) -> Option<f64> {
    kind.def.limit.as_ref()?;
    if !player.db.flag(&["UmbralWell"], &EvalConfig::default()) {
        return None;
    }
    let mut db = player.with_enemy();
    db.add_list(&summon.setup.mods);
    let effect = db.sum(ModType::Base, &["UmbralWellBuffValue"], &summon.cfg);
    (effect > 0.0).then_some(effect)
}

/// Gives the player the Umbral Souls of the minions that the active skills summon.
pub(in crate::calc) fn apply_umbral_souls(
    env: &mut Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) {
    if !env.db.flag(&["UmbralWell"], &EvalConfig::default()) {
        return;
    }
    let mut souls = Vec::new();
    for group in enabled_groups(doc) {
        let env = env.of_group(doc, group);
        for entry in group_active_skills(group, data) {
            let choice = entry.gem.map(|gem| &gem.minion);
            let Some(kind) = minion_kind(env, entry.skill, choice, data) else {
                continue;
            };
            let summon = resolve_skill(env, &entry, group.slot.as_deref(), data, constants);
            let Some(effect) = soul_effect(env, &kind, &summon) else {
                continue;
            };
            let count = group
                .group_count
                .or_else(|| entry.gem.map(|gem| gem.count))
                .unwrap_or(SkillCount::ONE);
            souls.extend(soul_stats(&entry.skill.id).iter().map(|(name, flags)| {
                Mod::number(name, ModType::Inc, effect * count.get())
                    .with_source("Umbral Well")
                    .with_flags(*flags)
            }));
        }
    }
    env.db.add_list(&souls);
}
