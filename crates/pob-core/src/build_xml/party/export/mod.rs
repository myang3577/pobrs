//! The buffs that a build exports for the members of its party (upstream `buffExports` of
//! `CalcPerform.lua`, and `PartyTab:exportBuffs`). "Export Support" of the Import/Export tab
//! turns the export on.

mod enemy;
mod source_mod;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

pub use self::enemy::{exports_enemy_mod, exports_enemy_mod_name};
pub use self::source_mod::{format_source_mod, format_tag, lua_tostring};
use super::PartyBox;

/// A buff that the build exports.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ExportedBuff {
    /// Effect, where 1 is 100% (`effectMult`).
    pub effect_mult: f64,
    /// Whether the curse is a mark (`isMark`).
    pub is_mark: bool,
    /// Modifier lines, as `modLib.formatSourceMod` writes them.
    pub mods: Vec<String>,
}

/// The buffs that a build exports, by box.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PartyExports {
    /// Lines of the Party Member Stats box (`PlayerMods`).
    pub player_mods: BTreeSet<String>,
    /// Auras by name. The debuff of an aura that has a buff of the same name is
    /// `<name>_Debuff`.
    pub auras: BTreeMap<String, ExportedBuff>,
    /// Buffs that also affect allies (`otherEffects`), by name.
    pub other_effects: BTreeMap<String, ExportedBuff>,
    /// Modifier lines of the auras that the modifiers of the build give (`extraAura`).
    pub extra_auras: Vec<String>,
    /// Curse limit (`CurseLimit`).
    pub curse_limit: f64,
    /// Curses and marks by name.
    pub curses: BTreeMap<String, ExportedBuff>,
    /// Warcries by name.
    pub warcries: BTreeMap<String, ExportedBuff>,
    /// Link skills by name.
    pub links: BTreeMap<String, ExportedBuff>,
    /// Conditions of the enemy.
    pub enemy_conditions: BTreeSet<String>,
    /// Modifier lines of the enemy, by modifier name.
    pub enemy_mods: BTreeMap<String, Vec<String>>,
}

const OTHER_EFFECTS: &str = "otherEffects";
const EXTRA_AURA: &str = "extraAura";

impl PartyExports {
    /// The text of the box `b`, as `PartyTab:exportBuffs` writes it. Empty when the box has
    /// nothing to export.
    #[must_use]
    pub fn text(&self, b: PartyBox) -> String {
        let entries: Vec<String> = match b {
            PartyBox::PartyMemberStats => self.player_mods.iter().cloned().collect(),
            PartyBox::Aura => self.aura_entries(),
            PartyBox::Curse => {
                let limit = format!("--- Curse Limit ---\n{}", lua_tostring(self.curse_limit));
                std::iter::once(limit)
                    .chain(self.curses.iter().map(|(name, curse)| {
                        let mark = if curse.is_mark { "true" } else { "false" };
                        let head = format!("{name}\n{}\n{mark}", effect_text(curse));
                        with_mods(head, &curse.mods)
                    }))
                    .collect()
            }
            PartyBox::Warcry => buff_entries(&self.warcries),
            PartyBox::Link => buff_entries(&self.links),
            PartyBox::EnemyConditions => self.enemy_conditions.iter().cloned().collect(),
            PartyBox::EnemyMods => self
                .enemy_mods
                .iter()
                .map(|(name, mods)| {
                    std::iter::once(name.as_str())
                        .chain(mods.iter().map(String::as_str))
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .collect(),
        };
        entries.join("\n")
    }

    /// The entries of the Aura box in name order, with `otherEffects` and `extraAura` among the
    /// names of the auras.
    fn aura_entries(&self) -> Vec<String> {
        let mut entries: BTreeMap<&str, String> = self
            .auras
            .iter()
            .map(|(name, aura)| {
                let head = format!("{name}\n{}", effect_text(aura));
                (name.as_str(), with_mods(head, &aura.mods))
            })
            .collect();
        if !self.other_effects.is_empty() {
            let lines = self.other_effects.iter().flat_map(|(name, buff)| {
                let effect = effect_text(buff);
                buff.mods
                    .iter()
                    .map(move |m| format!("{name}|{effect}|{m}"))
            });
            let lines: Vec<String> = lines.collect();
            entries.insert(OTHER_EFFECTS, with_mods(OTHER_EFFECTS.to_owned(), &lines));
        }
        if !self.extra_auras.is_empty() {
            entries.insert(
                EXTRA_AURA,
                with_mods(EXTRA_AURA.to_owned(), &self.extra_auras),
            );
        }
        entries.into_values().collect()
    }
}

/// `tostring(effectMult * 100)`.
fn effect_text(buff: &ExportedBuff) -> String {
    lua_tostring(buff.effect_mult * 100.0)
}

/// The lines of an entry: `head`, the modifier lines, and `---`.
fn with_mods(head: String, mods: &[String]) -> String {
    std::iter::once(head)
        .chain(mods.iter().cloned())
        .chain(std::iter::once("---".to_owned()))
        .collect::<Vec<_>>()
        .join("\n")
}

fn buff_entries(buffs: &BTreeMap<String, ExportedBuff>) -> Vec<String> {
    buffs
        .iter()
        .map(|(name, buff)| with_mods(format!("{name}\n{}", effect_text(buff)), &buff.mods))
        .collect()
}
