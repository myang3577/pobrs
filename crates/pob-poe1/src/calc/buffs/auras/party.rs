//! The buffs of the party members on the player, the minions, and the enemy
//! (`CalcPerform.lua:3095-3215`).

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};

use super::BuffPass;
use crate::calc::buffs::enemy::modifiers::resolve_player_tags;
use crate::calc::buffs::gems::minion_buffs::MinionBuff;
use crate::calc::buffs::merge_mods;
use crate::calc::buffs::party::AllyBuff;
use crate::calc::setup::Env;

/// The modifiers of a buff, each scaled by `scale` and its own factor.
fn scaled(buff: &AllyBuff, scale: f64, env: &Env<'_>) -> Vec<Mod> {
    buff.mods
        .iter()
        .map(|(m, factor)| super::scale_buff_mod(m.clone(), scale * factor, &env.db.state))
        .collect()
}

impl BuffPass {
    /// Whether the player has the condition, from a skill or from the setup.
    fn player_has(&self, env: &Env<'_>, condition: &str) -> bool {
        self.conditions.iter().any(|c| c == condition)
            || env.db.state.conditions.get(condition) == Some(&true)
    }

    /// Gives a buff to the minions. The minions merge it with their buff of the name, which keeps
    /// the higher value of each modifier (`mergeBuff`). With `inc`, the buff scales by
    /// `1 + inc / 100` and the effect of buffs on the minion, else it does not scale.
    fn ally_minion_buff(&mut self, name: &str, aura: bool, mods: Vec<Mod>, inc: Option<f64>) {
        for m in mods {
            self.minion_buffs.push(MinionBuff {
                name: name.to_owned(),
                aura,
                unscalable: inc.is_none(),
                m,
                inc: inc.unwrap_or(0.0),
                more: 1.0,
                cfg: EvalConfig::default(),
            });
        }
    }

    /// Applies the buffs of the party members after the buffs of the skills.
    pub(super) fn apply_party(&mut self, env: &Env<'_>) {
        let party = std::mem::take(&mut self.party);
        self.party_other_effects(env, &party.other_effects);
        let cannot_affect_self = env
            .db
            .flag(&["AlliesAurasCannotAffectSelf"], &EvalConfig::default());
        for (auras, vaal) in [(&party.auras, false), (&party.vaal_auras, true)] {
            for aura in auras {
                self.party_aura(env, aura, vaal, cannot_affect_self);
            }
        }
        for warcry in &party.warcries {
            self.party_buff(env, "Warcry", warcry);
        }
        for link in &party.links {
            self.party_buff(env, "Link", link);
        }
        self.party = party;
    }

    /// `otherEffects`: buffs that the party members share. They scale with the effect of buffs on
    /// the player.
    fn party_other_effects(&mut self, env: &Env<'_>, buffs: &[AllyBuff]) {
        let names = ["BuffEffectOnSelf", "AuraEffectOnSelf"];
        let cfg = EvalConfig::default();
        let inc = env.db.sum(ModType::Inc, &names, &cfg);
        let more = env.db.more(&names, &cfg);
        for buff in buffs {
            self.conditions
                .push(format!("AffectedBy{}", buff.name.replace(' ', "")));
            let mods = scaled(buff, (buff.effect + inc) / 100.0 * more, env);
            merge_mods(&mut self.merged, format!("Buff:{}", buff.name), mods);
            let minion_mods = buff.mods.iter().map(|(m, _)| m.clone()).collect();
            self.ally_minion_buff(&buff.name, true, minion_mods, Some(buff.effect - 100.0));
        }
    }

    fn party_aura(&mut self, env: &Env<'_>, aura: &AllyBuff, vaal: bool, cannot_affect_self: bool) {
        let compressed = aura.name.replace(' ', "");
        let condition = format!("AffectedBy{compressed}");
        let mods = scaled(aura, aura.effect / 100.0, env);
        if !cannot_affect_self && !self.player_has(env, &condition) {
            self.conditions.push("AffectedByAura".to_owned());
            if vaal && let Some(rest) = aura.name.get(5..) {
                self.conditions
                    .push(format!("AffectedBy{}", rest.replace(' ', "")));
            }
            self.conditions.push(condition);
            merge_mods(
                &mut self.merged,
                format!("Aura:{}", aura.name),
                mods.clone(),
            );
        }
        // The minions do not take an aura that they have (`AffectedBy<name>`).
        if !self.minion_buffs.has_buff(&aura.name) {
            self.ally_minion_buff(&aura.name, true, mods, None);
        }
    }

    /// A warcry or a link of a party member, unless the player has a buff of the name.
    fn party_buff(&mut self, env: &Env<'_>, kind: &str, buff: &AllyBuff) {
        let condition = format!("AffectedBy{}", buff.name.replace(' ', ""));
        let mods = scaled(buff, buff.effect / 100.0, env);
        if !self.player_has(env, &condition) {
            self.conditions.push(format!("AffectedBy{kind}"));
            self.conditions.push(condition);
            let key = format!("{kind}:{}", buff.name);
            merge_mods(&mut self.merged, key.clone(), mods.clone());
            // The merge compares the tags that read the party member, so resolve them after it.
            if kind == "Link"
                && let Some(merged) = self.merged.get_mut(&key)
            {
                *merged = std::mem::take(merged)
                    .into_iter()
                    .filter_map(|m| env.party_member.resolve_link_stats(m))
                    .collect();
            }
        }
        if kind == "Warcry" {
            self.ally_minion_buff(&buff.name, false, mods, None);
        }
    }
}

/// Puts the aura debuffs of the party members on the enemy, unless it has a debuff of the name.
pub(super) fn apply_party_debuffs(env: &mut Env<'_>, debuffs: &[AllyBuff]) {
    if !env.mode.effective() {
        return;
    }
    for debuff in debuffs {
        let condition = format!("AffectedBy{}", debuff.name.replace(' ', ""));
        if env.enemy_db.state.conditions.get(&condition) == Some(&true) {
            continue;
        }
        env.enemy_db.state.set_condition(&condition, true);
        env.db.state.set_condition(&condition, true);
        for m in scaled(debuff, debuff.effect / 100.0, env) {
            if let Some(m) = resolve_player_tags(m, &env.db) {
                env.enemy_db.add_mod(m);
            }
        }
    }
}

/// Applies the `extraAura` modifiers of the party members, scaled by the effect of buffs on the
/// player (`applyAlliedExtraAura`). The minions get them in their own calculation.
pub(super) fn apply_party_extra_auras(env: &mut Env<'_>) {
    let cfg = EvalConfig::default();
    let names = ["BuffEffectOnSelf", "AuraEffectOnSelf"];
    let scale = (1.0 + env.db.sum(ModType::Inc, &names, &cfg) / 100.0) * env.db.more(&names, &cfg);
    for m in env.party_extra_auras.clone() {
        let m = super::scale_buff_mod(m, scale, &env.db.state);
        env.db.add_mod(m);
    }
}
