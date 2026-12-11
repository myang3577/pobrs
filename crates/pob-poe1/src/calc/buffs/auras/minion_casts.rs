//! Buffs, auras, curses, and debuffs of the minions of the player (`CalcPerform.lua:2299-2361` and
//! `2875-3092`).

use std::collections::BTreeSet;

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};

use super::{BuffPass, scale_buff_mod};
use crate::calc::buffs::gems::GlobalEffectMeta;
use crate::calc::buffs::merge_mods;
use crate::calc::offence::skill::minions::{MinionCast, spectre_mods, visit_casts};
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

/// Adds the effects of the minions to `pass`.
pub(super) fn add(env: &mut Env<'_>, pass: &mut BuffPass) {
    visit_casts(env, &mut |cast| pass.add_minion_cast(env, cast));
    let spectres = spectre_mods(env);
    if spectres.has_beast {
        env.db.state.set_condition("HaveBeastSpectre", true);
    }
    pass.curses.add_minion_limit(spectres.curse_limit);
    if !spectres.player.is_empty() {
        pass.merged
            .insert("Buff:Spectre".to_owned(), spectres.player);
    }
    env.spectre_mods = spectres.minions;
}

impl BuffPass {
    fn add_minion_cast(&mut self, env: &Env<'_>, cast: &MinionCast<'_>) {
        // The player takes an aura of a minion only without the same aura of another caster.
        let affected: BTreeSet<String> = self.conditions.iter().cloned().collect();
        let takes_auras = !env
            .db
            .flag(&["AlliesAurasCannotAffectSelf"], &EvalConfig::default());
        for (name, m, meta) in cast.effects() {
            match meta.effect_type.as_str() {
                "Buff" => {
                    if cast.affects_player(m) {
                        self.add_player_buff(env, cast, (name, m, meta), &BUFF);
                        merge_mods(&mut self.merged, format!("Buff:{name}"), vec![m.clone()]);
                    }
                    if cast.affects_minions(m, meta) {
                        self.minion_buffs.push(cast.minion_buff(name, m, meta));
                    }
                }
                "Aura" if cast.shares_auras() => {
                    let condition = format!("AffectedBy{}", name.replace(' ', ""));
                    if takes_auras && !affected.contains(&condition) {
                        self.add_player_buff(env, cast, (name, m, meta), &AURA);
                    }
                    self.minion_buffs.push(cast.minion_buff(name, m, meta));
                }
                "Curse" => {
                    let store = (cast.skill_db as &dyn ModStore, cast.cfg);
                    self.curses
                        .add_minion_curse(env, (name, m), store, cast.types);
                }
                "Debuff" | "AuraDebuff" => {
                    self.debuffs
                        .add(name, m.clone(), meta, cast.skill_db, cast.cfg);
                }
                _ => {}
            }
        }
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
