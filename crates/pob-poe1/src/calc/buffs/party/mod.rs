//! Effects of the buffs of the party members: the Party tab of upstream and the party code of
//! `CalcPerform.lua`.

mod convert;
#[cfg(test)]
mod tests;

use pob_core::build_xml::{BuffList, FormattedMod, PartyBuff, PartySection, TagValue};
use pob_core::mod_db::{Mod, ModStore};

use convert::{party_mod, party_mods};

use super::enemy::modifiers::{reads_player, resolve_player_tags};
use crate::calc::setup::Env;

/// A buff of a party member.
#[derive(Debug, Clone)]
pub(in crate::calc) struct AllyBuff {
    pub(in crate::calc) name: String,
    /// Effect in percent.
    pub(in crate::calc) effect: f64,
    pub(in crate::calc) is_mark: bool,
    /// Modifiers at 100% effect, with an extra factor of their scale: the `warcryPowerBonus` of
    /// their first tag for a warcry, else 1.
    pub(in crate::calc) mods: Vec<(Mod, f64)>,
}

/// The buffs of the party members, as engine modifiers.
#[derive(Debug, Clone, Default)]
pub(in crate::calc) struct PartyEffects {
    /// `otherEffects` of the Aura box: buffs that the party members share.
    pub(in crate::calc) other_effects: Vec<AllyBuff>,
    pub(in crate::calc) auras: Vec<AllyBuff>,
    pub(in crate::calc) vaal_auras: Vec<AllyBuff>,
    pub(in crate::calc) aura_debuffs: Vec<AllyBuff>,
    pub(in crate::calc) vaal_aura_debuffs: Vec<AllyBuff>,
    /// Modifiers of `extraAura` of the Aura box.
    pub(in crate::calc) extra_auras: Vec<Mod>,
    pub(in crate::calc) warcries: Vec<AllyBuff>,
    pub(in crate::calc) links: Vec<AllyBuff>,
    pub(in crate::calc) curses: Vec<AllyBuff>,
    /// Curse limit of the party member that applies the curses.
    pub(in crate::calc) curse_limit: f64,
}

/// The `warcryPowerBonus` of the first tag of a modifier, or 1.
fn power_bonus(m: &FormattedMod) -> f64 {
    m.tags
        .first()
        .and_then(|tag| match tag.get("warcryPowerBonus")? {
            TagValue::Number(n) => Some(*n),
            TagValue::Text(text) => text.parse().ok(),
            TagValue::True => None,
        })
        .unwrap_or(1.0)
}

fn ally_buff(name: &str, buff: &PartyBuff, warcry: bool) -> AllyBuff {
    AllyBuff {
        name: name.to_owned(),
        effect: buff.effect_mult,
        is_mark: buff.is_mark,
        mods: buff
            .mods
            .iter()
            .filter_map(|m| {
                let bonus = if warcry { power_bonus(m) } else { 1.0 };
                party_mod(m).map(|converted| (converted, bonus))
            })
            .collect(),
    }
}

/// The buffs of a group, and of its Vaal buffs.
fn group(list: &BuffList, mod_type: &str, warcry: bool) -> (Vec<AllyBuff>, Vec<AllyBuff>) {
    let Some(group) = list.group(mod_type) else {
        return (Vec::new(), Vec::new());
    };
    let convert = |buffs: &std::collections::BTreeMap<String, PartyBuff>| {
        buffs
            .iter()
            .map(|(name, buff)| ally_buff(name, buff, warcry))
            .collect()
    };
    (convert(&group.buffs), convert(&group.vaal))
}

impl PartyEffects {
    /// The effects of the party section, or none when its effects are disabled.
    pub(in crate::calc) fn new(party: &PartySection) -> Self {
        let buffs = party.buffs();
        let (auras, vaal_auras) = group(&buffs.auras, "Aura", false);
        let (aura_debuffs, vaal_aura_debuffs) = group(&buffs.auras, "AuraDebuff", false);
        let extra_auras = buffs
            .auras
            .group("extraAura")
            .into_iter()
            .flat_map(|g| g.buffs.values())
            .flat_map(|buff| party_mods(&buff.mods))
            .collect();
        Self {
            other_effects: group(&buffs.auras, "otherEffects", false).0,
            auras,
            vaal_auras,
            aura_debuffs,
            vaal_aura_debuffs,
            extra_auras,
            warcries: group(&buffs.warcries, "Warcry", true).0,
            links: group(&buffs.links, "Link", false).0,
            curses: group(&buffs.curses, "Curse", false).0,
            curse_limit: buffs.curses.limit.unwrap_or(0.0),
        }
    }

    /// The effect of the aura `name` of a party member, in percent. Vaal auras do not count, as
    /// upstream looks them up by name in the group of the other auras.
    pub(in crate::calc) fn aura_effect(&self, name: &str) -> Option<f64> {
        self.auras.iter().find(|a| a.name == name).map(|a| a.effect)
    }
}

/// The modifiers of the enemy: the Enemy Conditions and Enemy Modifiers boxes.
pub(in crate::calc) fn enemy_mods(party: &PartySection) -> Vec<Mod> {
    party_mods(&party.buffs().enemy_mods)
}

/// Adds the modifiers of the Enemy Modifiers box that read the player, with the values of the
/// player after its buffs. Upstream reads the player when it reads the modifier.
pub(in crate::calc) fn add_enemy_mods_of_player(env: &mut Env<'_>) {
    for m in enemy_mods(&env.doc.party) {
        if m.tags.iter().any(reads_player)
            && let Some(m) = resolve_player_tags(m, &env.db)
        {
            env.enemy_db.add_mod(m);
        }
    }
}
