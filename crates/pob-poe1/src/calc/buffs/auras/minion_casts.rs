//! Buffs, auras, curses, and debuffs of the minions of the player (`CalcPerform.lua:2299-2361` and
//! `2875-3092`).

use std::collections::BTreeSet;

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};

use super::{BuffPass, scale_buff_mod};
use crate::calc::buffs::gems::minion_buffs::MinionBuff;
use crate::calc::buffs::gems::{ActiveGem, GemGroup, GlobalEffectMeta};
use crate::calc::buffs::merge_mods;
use crate::calc::buffs::party::export;
use crate::calc::offense::skill::minions::{MinionCast, specter_mods, visit_skill_casts};
use crate::calc::setup::Env;

/// Effect multipliers of a buff on the player: those of the minion, and those of the player.
struct PlayerEffect {
    minion: &'static [&'static str],
    minion_more: &'static [&'static str],
    player: &'static [&'static str],
}

const AURA: PlayerEffect = PlayerEffect {
    minion: &[
        "AuraEffect",
        "BuffEffect",
        "BuffEffectOnPlayer",
        "AuraBuffEffect",
    ],
    minion_more: &["AuraEffect", "BuffEffect", "AuraBuffEffect"],
    player: &["BuffEffectOnSelf", "AuraEffectOnSelf"],
};

const BUFF: PlayerEffect = PlayerEffect {
    minion: &["BuffEffect", "BuffEffectOnPlayer"],
    minion_more: &["BuffEffect", "BuffEffectOnPlayer"],
    player: &["BuffEffectOnSelf"],
};

/// Adds the minion casts of an active skill at its position in the skill order.
pub(super) fn add_skill<'a>(
    env: &Env<'a>,
    group: &GemGroup<'a>,
    active: &ActiveGem<'a>,
    pass: &mut BuffPass,
) {
    visit_skill_casts(env, group, active, &mut |cast| {
        pass.add_minion_cast(env, cast);
    });
}

/// Adds the innate modifiers of the player's specters.
pub(super) fn add_specter_mods(env: &mut Env<'_>, pass: &mut BuffPass) {
    let specters = specter_mods(env);
    if specters.has_beast {
        env.db.state.set_condition("HaveBeastSpectre", true);
    }
    pass.curses.add_minion_limit(specters.curse_limit);
    if !specters.player.is_empty() {
        pass.merged
            .insert("Buff:Spectre".to_owned(), specters.player);
    }
    env.specter_mods = specters.minions;
}

impl BuffPass {
    fn add_minion_cast(&mut self, env: &Env<'_>, cast: &MinionCast<'_>) {
        let debuffs = &self.debuffs;
        let enemy_affected = |name: &str| debuffs.affects(name);
        export::collect_minion_cast(env, cast, &enemy_affected, self.exports.as_mut());
        // The player takes an aura of a minion only without the same aura of another caster.
        let affected: BTreeSet<String> = self.conditions.iter().cloned().collect();
        let takes_auras = !env
            .db
            .flag(&["AlliesAurasCannotAffectSelf"], &EvalConfig::default());
        // Check auras from earlier casts before adding any modifier of this cast.
        let mut minion_buffs = Vec::new();
        for (name, m, meta) in cast.effects() {
            if !self.mode_applies(&meta.effect_type) {
                continue;
            }
            match meta.effect_type.as_str() {
                "Buff" => {
                    if cast.affects_player(m) {
                        self.add_player_buff(env, cast, (name, m, meta), &BUFF);
                        merge_mods(&mut self.merged, format!("Buff:{name}"), vec![m.clone()]);
                    }
                    if cast.affects_minions(m, meta) {
                        minion_buffs.push(cast.minion_buff(name, m, meta));
                    }
                }
                "Aura" if cast.shares_auras() => {
                    let player_takes_aura = takes_auras
                        && !affected.contains(&format!("AffectedBy{}", name.replace(' ', "")));
                    minion_buffs.extend(self.add_minion_aura(
                        env,
                        cast,
                        (name, m, meta),
                        player_takes_aura,
                    ));
                }
                "Curse" => {
                    let store = (cast.skill_db as &dyn ModStore, cast.cfg);
                    self.curses
                        .add_minion_curse(env, (cast.skill_id, name, m), store, cast.types);
                }
                "Debuff" | "AuraDebuff" => {
                    let stores = (env.db.as_dyn(), cast.skill_db.as_dyn());
                    self.debuffs.add(name, m.clone(), meta, stores, cast.cfg);
                }
                _ => {}
            }
        }
        for buff in minion_buffs {
            self.minion_buffs.push(buff);
        }
    }

    fn add_minion_aura(
        &mut self,
        env: &Env<'_>,
        cast: &MinionCast<'_>,
        (name, m, meta): (&str, &Mod, &GlobalEffectMeta),
        player_takes_aura: bool,
    ) -> Option<MinionBuff> {
        if player_takes_aura {
            self.add_player_buff(env, cast, (name, m, meta), &AURA);
        }
        (!self.minion_buffs.has_aura(name)).then(|| cast.minion_buff(name, m, meta))
    }

    fn add_player_buff(
        &mut self,
        env: &Env<'_>,
        cast: &MinionCast<'_>,
        (name, m, meta): (&str, &Mod, &GlobalEffectMeta),
        effect: &PlayerEffect,
    ) {
        let scale = if meta.unscalable {
            1.0
        } else {
            let global = EvalConfig::default();
            let inc = cast.skill_db.sum(ModType::Inc, effect.minion, cast.cfg)
                + env.db.sum(ModType::Inc, effect.player, &global);
            let more = cast.skill_db.more(effect.minion_more, cast.cfg)
                * env.db.more(effect.player, &global);
            (1.0 + inc / 100.0) * more
        };
        self.record_affected_by(&meta.effect_type, name);
        let scaled = scale_buff_mod(m.clone(), scale, &env.db.state);
        let key = format!("{}:{name}", meta.effect_type);
        merge_mods(&mut self.merged, key, vec![scaled]);
    }
}
