//! Effects of the buffs of the party members: the Party tab of upstream and the party code of
//! `CalcPerform.lua`.

mod convert;
pub(in crate::calc) mod export;
#[cfg(test)]
mod tests;

use pob_core::build_xml::{self, PartySection};
use pob_core::mod_db::{Mod, ModStore};

use super::enemy::modifiers::{reads_player, resolve_player_tags};
use crate::calc::setup::Env;
use convert::party_mod;

/// A buff of a party member.
pub(in crate::calc) type AllyBuff = build_xml::AllyBuff<Mod>;
/// The buffs of the party members, as engine modifiers.
pub(in crate::calc) type PartyEffects = build_xml::AllyEffects<Mod>;

/// The effects of the party section, or none when its effects are disabled.
pub(in crate::calc) fn party_effects(party: &PartySection) -> PartyEffects {
    party.buffs().ally_effects(party_mod)
}

/// The modifiers of the enemy: the Enemy Conditions and Enemy Modifiers boxes.
pub(in crate::calc) fn enemy_mods(party: &PartySection) -> Vec<Mod> {
    party
        .buffs()
        .enemy_mods
        .iter()
        .filter_map(party_mod)
        .collect()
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
