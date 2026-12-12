//! The buffs of the party members by use in the calculation (upstream `env.partyMembers`).

use std::collections::BTreeMap;

use super::PartyBuffs;
use super::buffs::{BuffList, PartyBuff};
use super::formatted::{FormattedMod, TagValue};

/// A buff of a party member, with the modifiers of a game.
#[derive(Debug, Clone, PartialEq)]
pub struct AllyBuff<M> {
    /// Buff name.
    pub name: String,
    /// Effect in percent.
    pub effect: f64,
    /// Whether the curse is a mark.
    pub is_mark: bool,
    /// Whether a modifier has the `remnant` tag (`isRemnantBuff`).
    pub remnant: bool,
    /// Modifiers at 100% effect, each with an extra factor of its scale: the `warcryPowerBonus`
    /// of its first tag for a warcry, else 1.
    pub mods: Vec<(M, f64)>,
}

/// The buffs of the party members by use in the calculation.
#[derive(Debug, Clone, PartialEq)]
pub struct AllyEffects<M> {
    /// `otherEffects` of the Aura box: buffs that the party members share.
    pub other_effects: Vec<AllyBuff<M>>,
    /// Auras.
    pub auras: Vec<AllyBuff<M>>,
    /// Vaal auras.
    pub vaal_auras: Vec<AllyBuff<M>>,
    /// Auras that affect the enemy.
    pub aura_debuffs: Vec<AllyBuff<M>>,
    /// Vaal auras that affect the enemy.
    pub vaal_aura_debuffs: Vec<AllyBuff<M>>,
    /// Modifiers of `extraAura` of the Aura box.
    pub extra_auras: Vec<M>,
    /// Warcries.
    pub warcries: Vec<AllyBuff<M>>,
    /// Link skills.
    pub links: Vec<AllyBuff<M>>,
    /// Curses and marks.
    pub curses: Vec<AllyBuff<M>>,
    /// Curse limit of the party member. 0 without one.
    pub curse_limit: f64,
}

impl<M> Default for AllyEffects<M> {
    fn default() -> Self {
        Self {
            other_effects: Vec::new(),
            auras: Vec::new(),
            vaal_auras: Vec::new(),
            aura_debuffs: Vec::new(),
            vaal_aura_debuffs: Vec::new(),
            extra_auras: Vec::new(),
            warcries: Vec::new(),
            links: Vec::new(),
            curses: Vec::new(),
            curse_limit: 0.0,
        }
    }
}

impl<M> AllyEffects<M> {
    /// The effect of the aura `name`, in percent. Vaal auras do not count, as upstream looks them
    /// up by name among the other auras.
    #[must_use]
    pub fn aura_effect(&self, name: &str) -> Option<f64> {
        self.auras.iter().find(|a| a.name == name).map(|a| a.effect)
    }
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

struct Converter<F> {
    convert: F,
}

impl<M, F: Fn(&FormattedMod) -> Option<M>> Converter<F> {
    fn buff(&self, name: &str, buff: &PartyBuff, warcry: bool) -> AllyBuff<M> {
        AllyBuff {
            name: name.to_owned(),
            effect: buff.effect_mult,
            is_mark: buff.is_mark,
            remnant: buff
                .mods
                .iter()
                .any(|m| m.tags.iter().any(|tag| tag.contains_key("remnant"))),
            mods: buff
                .mods
                .iter()
                .filter_map(|m| {
                    let bonus = if warcry { power_bonus(m) } else { 1.0 };
                    (self.convert)(m).map(|converted| (converted, bonus))
                })
                .collect(),
        }
    }

    fn buffs(&self, buffs: &BTreeMap<String, PartyBuff>, warcry: bool) -> Vec<AllyBuff<M>> {
        buffs
            .iter()
            .map(|(name, buff)| self.buff(name, buff, warcry))
            .collect()
    }

    /// The buffs of a group, and its Vaal buffs.
    fn group(&self, list: &BuffList, mod_type: &str) -> (Vec<AllyBuff<M>>, Vec<AllyBuff<M>>) {
        let warcry = mod_type == "Warcry";
        list.group(mod_type).map_or_else(Default::default, |g| {
            (self.buffs(&g.buffs, warcry), self.buffs(&g.vaal, warcry))
        })
    }
}

impl PartyBuffs {
    /// The buffs by use in the calculation, with the modifiers that `convert` gives.
    pub fn ally_effects<M>(&self, convert: impl Fn(&FormattedMod) -> Option<M>) -> AllyEffects<M> {
        let c = Converter { convert };
        let (auras, vaal_auras) = c.group(&self.auras, "Aura");
        let (aura_debuffs, vaal_aura_debuffs) = c.group(&self.auras, "AuraDebuff");
        let extra_auras = self
            .auras
            .group("extraAura")
            .into_iter()
            .flat_map(|g| g.buffs.values())
            .flat_map(|buff| &buff.mods)
            .filter_map(&c.convert)
            .collect();
        AllyEffects {
            other_effects: c.group(&self.auras, "otherEffects").0,
            auras,
            vaal_auras,
            aura_debuffs,
            vaal_aura_debuffs,
            extra_auras,
            warcries: c.group(&self.warcries, "Warcry").0,
            links: c.group(&self.links, "Link").0,
            curses: c.group(&self.curses, "Curse").0,
            curse_limit: self.curses.limit.unwrap_or(0.0),
        }
    }
}
