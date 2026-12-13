//! The auras and the aura debuffs of the skills of the minions (`CalcPerform.lua:2776-2784` and
//! `2856-2860`).

use pob_core::mod_db::Mod;

use super::skill_buffs::export_mod;
use super::{ExportMod, Exported, SkillExports};
use crate::calc::skill::GlobalMod;

impl SkillExports {
    /// An aura of a minion, with the modifier source `source`. An earlier export of the name
    /// becomes `<name>_Debuff`.
    pub(in crate::calc::buffs) fn add_minion_aura(
        &mut self,
        name: &str,
        mult: f64,
        (globals, extra, source): (&[GlobalMod], &[Mod], Option<&str>),
    ) {
        if let Some(old) = self.auras.remove(name) {
            self.auras.insert(format!("{name}_Debuff"), old);
        }
        let with_source = |mut exported: ExportMod| {
            if let Some(source) = source {
                exported.m.source = Some(source.to_owned());
            }
            exported
        };
        let mods = globals
            .iter()
            .map(export_mod)
            .chain(extra.iter().cloned().map(|m| ExportMod { m, tags: None }))
            .map(with_source);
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
