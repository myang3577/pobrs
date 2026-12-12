//! The buffs of the party members on a minion of the player (`CalcPerform.lua:2888-2995` and
//! `3296-3306`).

use std::collections::BTreeMap;

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};

use crate::calc::buffs::{merge_mod, scale_in};

const AURA_EFFECT_ON_SELF: [&str; 2] = ["BuffEffectOnSelf", "AuraEffectOnSelf"];

/// How a minion takes a buff of a party member.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::calc) enum PartyRule {
    /// `otherEffects`: the effect in percent adds to the effect of buffs on the minion.
    Shared { effect: f64, remnant: bool },
    /// An aura or a Vaal aura, already scaled. The minion does not take an aura that it has.
    Aura,
    /// A warcry, already scaled. The minion does not take a warcry that it has.
    Warcry,
}

/// A buff of a party member for the minions.
#[derive(Debug, Clone)]
pub(in crate::calc) struct PartyMinionBuff {
    pub(in crate::calc) name: String,
    pub(in crate::calc) rule: PartyRule,
    pub(in crate::calc) mods: Vec<Mod>,
}

/// The buffs of the party members for the minions, in the order that upstream applies them.
#[derive(Debug, Clone, Default)]
pub(in crate::calc) struct PartyMinionBuffs {
    pub(in crate::calc) buffs: Vec<PartyMinionBuff>,
    /// `extraAura` modifiers. The minion gets each one, without a merge.
    pub(in crate::calc) extra_auras: Vec<Mod>,
}

fn effect_on_self(db: &ModDB<'_>) -> (f64, f64) {
    let cfg = EvalConfig::default();
    (
        db.sum(ModType::Inc, &AURA_EFFECT_ON_SELF, &cfg),
        db.more(&AURA_EFFECT_ON_SELF, &cfg),
    )
}

fn is_hidden(db: &ModDB<'_>) -> bool {
    db.flag(&["HiddenMonster"], &EvalConfig::default())
}

impl PartyMinionBuff {
    /// The modifiers that the minion with the modifiers `db` takes, or `None` when it does not
    /// take the buff. Sets the conditions of the buff on the minion.
    fn mods_for(&self, db: &mut ModDB<'_>) -> Option<Vec<Mod>> {
        let cfg = EvalConfig::default();
        let hidden = is_hidden(db);
        let condition = format!("AffectedBy{}", self.name.replace(' ', ""));
        let mods = match self.rule {
            PartyRule::Shared { effect, remnant } => {
                let takes_remnant = remnant && db.flag(&["CanReceiveRemnantBuffs"], &cfg);
                if hidden && !takes_remnant {
                    return None;
                }
                let (inc, more) = effect_on_self(db);
                let mult = (effect + inc) / 100.0 * more;
                self.mods
                    .iter()
                    .map(|m| scale_in(db, m.clone(), mult))
                    .collect()
            }
            PartyRule::Aura | PartyRule::Warcry => {
                if hidden || db.state.conditions.get(&condition) == Some(&true) {
                    return None;
                }
                let kind = if self.rule == PartyRule::Aura {
                    "AffectedByAura"
                } else {
                    "AffectedByWarcry"
                };
                db.state.set_condition(kind, true);
                self.mods.clone()
            }
        };
        db.state.set_condition(&condition, true);
        Some(mods)
    }
}

impl PartyMinionBuffs {
    /// Merges the buffs into `merged`, the buffs of the minion with the modifiers `db` by name.
    pub(super) fn merge_into<'a>(
        &'a self,
        db: &mut ModDB<'_>,
        merged: &mut BTreeMap<&'a str, Vec<Mod>>,
    ) {
        for buff in &self.buffs {
            let Some(mods) = buff.mods_for(db) else {
                continue;
            };
            let entry = merged.entry(&buff.name).or_default();
            for m in mods {
                merge_mod(entry, m);
            }
        }
    }

    /// Adds the `extraAura` modifiers, scaled by the effect of auras on the minion with the
    /// modifiers `db`.
    pub(super) fn add_extra_auras(&self, db: &mut ModDB<'_>) {
        if is_hidden(db) {
            return;
        }
        let (inc, more) = effect_on_self(db);
        db.scale_add_list(&self.extra_auras, (1.0 + inc / 100.0) * more);
    }
}
