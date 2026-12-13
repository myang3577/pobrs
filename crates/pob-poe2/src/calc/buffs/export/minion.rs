//! The auras and the aura debuffs of the skills of the minions (`CalcPerform.lua:2776-2784` and
//! `2856-2860`).

use super::skill_buffs::export_mod;
use super::{Exported, SkillExports};
use crate::calc::skill::GlobalMod;

impl SkillExports {
    /// An aura of a minion, with the modifier source `source`. An earlier export of the name
    /// becomes `<name>_Debuff`.
    pub(in crate::calc::buffs) fn add_minion_aura(
        &mut self,
        name: &str,
        mult: f64,
        (globals, source): (&[GlobalMod], Option<&str>),
    ) {
        if let Some(old) = self.auras.remove(name) {
            self.auras.insert(format!("{name}_Debuff"), old);
        }
        let mods = globals.iter().map(|gm| {
            let mut exported = export_mod(gm);
            if let Some(source) = source {
                exported.m.source = Some(source.to_owned());
            }
            exported
        });
        let exported = Exported::new(mult, mods.collect());
        self.auras.insert(name.to_owned(), exported);
    }

    /// An aura debuff of a minion, as `<name>_Debuff` when an aura of the name exports.
    pub(in crate::calc::buffs) fn add_minion_aura_debuff(
        &mut self,
        name: &str,
        mult: f64,
        globals: &[GlobalMod],
    ) {
        let key = if self.auras.contains_key(name) {
            format!("{name}_Debuff")
        } else {
            name.to_owned()
        };
        let mods = globals.iter().map(export_mod).collect();
        self.auras.insert(key, Exported::new(mult, mods));
    }
}
