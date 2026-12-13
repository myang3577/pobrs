//! The debuffs that the skills of minions inflict on the enemy (`CalcPerform.lua:2675-2885`).
//! Upstream builds the skills of each minion with an empty modifier store
//! (`CalcPerform.lua:1276-1283`), so only the skill and the supports of its summoner scale them.

use pob_core::mod_db::{ModDB, ModStore, ModType};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;

use super::{BuffCollector, merge_mod, scale_one, skill_cfg};
use crate::calc::setup::Env;
use crate::calc::skill::minions::{MinionKind, minion_level, minion_skills, stat_set_index};
use crate::calc::skill::{self, BuildOptions, MainSkill, MinionUse, SkillSetup};

/// The skill that summons a minion: the skill, its setup, and its level.
pub(super) struct Summon<'a> {
    pub(super) main: &'a MainSkill<'a>,
    pub(super) setup: &'a SkillSetup,
    pub(super) level: u32,
}

/// Adds the `Debuff` effects of the skills of the minion `kind` of `summon` to the debuffs on the
/// enemy, in the effective mode. The `AuraDebuff`, `Buff`, `Aura`, and `Curse` effects of minion
/// skills are not ported.
pub(super) fn collect(
    env: &Env,
    summon: &Summon<'_>,
    kind: &MinionKind<'_>,
    (data, constants): (&GameDataBundle, &Poe2Constants),
    collector: &mut BuffCollector,
) {
    if !env.mode.effective() {
        return;
    }
    let level = minion_level(env, summon.setup, summon.level, constants);
    let choice = summon.main.gem.map(|gem| &gem.minion);
    for (index, minion_skill) in minion_skills(kind, summon.setup, data)
        .into_iter()
        .enumerate()
    {
        let minion = MinionUse {
            summon: summon.main.skill,
            summon_types: &summon.setup.types,
            level,
            stat_set_index: stat_set_index(summon.main.skill, (index, minion_skill), choice),
        };
        let options = BuildOptions {
            collect_globals: true,
            include_alt_quality: false,
            minion: Some(minion),
            granted_by_support: false,
            level_db: &env.db,
        };
        let group_gems = summon.main.group_gems;
        let setup = skill::build_skill(
            minion_skill,
            None,
            group_gems,
            data,
            constants,
            0.0,
            options,
        );
        let cfg = skill_cfg(minion_skill, &setup.types);
        let mut db = ModDB::new();
        db.add_list(&setup.mods);
        let stacks = setup.data.get("stackCount").copied().unwrap_or(1.0);
        let mult = (1.0 + db.sum(ModType::Inc, &["DebuffEffect"], &cfg) / 100.0)
            * db.more(&["DebuffEffect"], &cfg);
        if stacks <= 0.0 {
            continue;
        }
        for gm in setup
            .global_mods
            .into_iter()
            .filter(|gm| gm.effect_type == "Debuff")
        {
            let scaled = scale_one(env, gm.modifier, mult * stacks);
            merge_mod(collector.debuffs.entry(gm.effect_name).or_default(), scaled);
        }
    }
}
