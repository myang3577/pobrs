//! The buffs, auras, and aura debuffs of the minions of the player that the build exports
//! (`CalcPerform.lua:2910-2914, 2989-2997, 3060-3066`).

use pob_core::build_xml::PartyExports;
use pob_core::mod_db::{EvalConfig, Mod, ModStore};

use super::lines::{buff_line, plain_line};
use super::{debuff_key, effect, exported, insert_aura, merged_list};
use crate::calc::buffs::{enemy::debuffs::stack_count, gems::GlobalEffectMeta};
use crate::calc::offense::skill::minions::MinionCast;
use crate::calc::setup::Env;

/// The modifiers of one buff of a minion skill, in the order of the skill.
struct CastBuff<'c> {
    name: &'c str,
    meta: &'c GlobalEffectMeta,
    mods: Vec<(&'c Mod, &'c GlobalEffectMeta)>,
}

/// Groups the effects of `cast` into buffs by type and name (`activeMinionSkill.buffList`).
fn cast_buffs<'c>(cast: &'c MinionCast<'_>) -> Vec<CastBuff<'c>> {
    let mut buffs: Vec<CastBuff<'c>> = Vec::new();
    for (name, m, meta) in cast.effects() {
        let same = |buff: &&mut CastBuff<'c>| {
            buff.name == name && buff.meta.effect_type == meta.effect_type
        };
        match buffs.iter_mut().find(same) {
            Some(buff) => buff.mods.push((m, meta)),
            None => buffs.push(CastBuff {
                name,
                meta,
                mods: vec![(m, meta)],
            }),
        }
    }
    buffs
}

impl CastBuff<'_> {
    /// The lines of the modifiers, with upstream's source: `Skill:<id>`, or
    /// `Spectre:<buff> - <minion>` for an aura of a specter (`setSpectreSource`).
    fn lines(&self, cast: &MinionCast<'_>, specter_source: bool) -> Vec<String> {
        self.mods
            .iter()
            .map(|(m, meta)| buff_line(&self.with_source(m, cast, specter_source), meta, None))
            .collect()
    }

    fn with_source(&self, m: &Mod, cast: &MinionCast<'_>, specter_source: bool) -> Mod {
        let mut m = m.clone();
        if let Some(minion) = cast.specter.filter(|_| specter_source) {
            m.source = Some(format!("Spectre:{} - {minion}", self.name));
        } else if let Some((_, id)) = cast
            .skill_ids
            .iter()
            .find(|(by_name, _)| m.source.as_deref() == Some(by_name.as_str()))
        {
            m.source = Some(id.clone());
        }
        m
    }
}

/// Exports the buffs of a skill of a minion. `enemy_affected` tells whether a debuff of the name
/// affected the enemy before the skill.
pub(in crate::calc::buffs) fn collect_minion_cast(
    env: &Env<'_>,
    cast: &MinionCast<'_>,
    enemy_affected: &dyn Fn(&str) -> bool,
    exports: Option<&mut PartyExports>,
) {
    let Some(exports) = exports else {
        return;
    };
    for buff in cast_buffs(cast) {
        let Some(&(first, _)) = buff.mods.first() else {
            continue;
        };
        match buff.meta.effect_type.as_str() {
            "Buff" if env.mode.buffs() && cast.affects_player(first) => {
                let mult = cast.ally_buff_effect(first);
                let buff_export = exported(mult, buff.lines(cast, false));
                exports
                    .other_effects
                    .insert(buff.name.to_owned(), buff_export);
            }
            "Aura" if env.mode.buffs() && cast.shares_auras() => {
                let mult = effect(cast.skill_db, cast.cfg, &["AuraEffect", "BuffEffect"]);
                let mut lines = buff.lines(cast, true);
                let extra = merged_list(cast.minion_db, cast.cfg, "ExtraAuraEffect");
                lines.extend(extra.iter().map(|m| {
                    let m = buff.with_source(m, cast, true);
                    plain_line(&m)
                }));
                insert_aura(&mut exports.auras, buff.name, exported(mult, lines));
            }
            "AuraDebuff"
                if env.mode.effective()
                    && reaches_enemy(cast, buff.meta)
                    && !enemy_affected(buff.name) =>
            {
                let names = ["AuraEffect", "BuffEffect", "DebuffEffect"];
                let mult = effect(cast.skill_db, cast.cfg, &names);
                let key = debuff_key(&exports.auras, buff.name);
                exports
                    .auras
                    .insert(key, exported(mult, buff.lines(cast, false)));
            }
            _ => {}
        }
    }
}

/// Whether the aura debuff has stacks and reaches the enemy (`CalcPerform.lua:3046-3063`).
fn reaches_enemy(cast: &MinionCast<'_>, meta: &GlobalEffectMeta) -> bool {
    let (stacks, _) = stack_count(cast.skill_db, cast.cfg, meta);
    let only_you = cast
        .skill_db
        .flag(&["SelfAurasOnlyAffectYou"], &EvalConfig::default());
    let linked = cast
        .skill_db
        .flag(&["SelfAurasAffectYouAndLinkedTarget"], cast.cfg);
    stacks > 0.0 && (!only_you || linked)
}
