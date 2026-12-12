//! The buffs that the build exports for its party members, with "Export Support" on (upstream
//! `buffExports` of `CalcPerform.lua`).

mod finish;
mod lines;
mod minion;
mod skill;
mod sources;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use pob_core::build_xml::{ExportedBuff, PartyExports};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};

pub(in crate::calc) use self::finish::finish;
pub(in crate::calc::buffs) use self::minion::collect_minion_cast;
pub(in crate::calc::buffs) use self::skill::{SkillExport, collect_skill};
pub(in crate::calc) use self::sources::tree_sources;
use super::super::same_mod_params;
use crate::calc::setup::Env;

/// Whether the calculation of `env` exports the buffs of the build.
pub(in crate::calc::buffs) fn exports(env: &Env<'_>) -> Option<PartyExports> {
    (env.doc.export_party() && env.mode.effective() && !env.is_minion).then(PartyExports::default)
}

/// The modifiers in the list entries `name` of `db`, with the source of the entry when they
/// have none.
fn list_mods(db: &dyn ModStore, cfg: &EvalConfig, name: &str) -> Vec<Mod> {
    db.tabulate(Some(ModType::List), &[name], cfg)
        .into_iter()
        .filter_map(|entry| {
            let (mut m, _, _) = super::super::decode_aura_entry(&entry.value)?;
            m.source = m.source.or(entry.source_mod.source);
            Some(m)
        })
        .collect()
}

/// The modifiers of the list `name` of `db`, where an equal modifier adds its value
/// (`ExtraAuraEffect` and the like).
fn merged_list(db: &dyn ModStore, cfg: &EvalConfig, name: &str) -> Vec<Mod> {
    let mut mods: Vec<Mod> = Vec::new();
    for m in list_mods(db, cfg, name) {
        match mods.iter_mut().find(|own| same_mod_params(own, &m)) {
            Some(own) => {
                if let (ModValue::Number(a), ModValue::Number(b)) = (&own.value, &m.value) {
                    own.value = ModValue::Number(a + b);
                }
            }
            None => mods.push(m),
        }
    }
    mods
}

/// `(1 + inc / 100) * more` of the modifiers `names` of `db`.
fn effect(db: &ModDB<'_>, cfg: &EvalConfig, names: &[&str]) -> f64 {
    (1.0 + db.sum(ModType::Inc, names, cfg) / 100.0) * db.more(names, cfg)
}

/// A buff that is not a mark, with its effect and its modifier lines.
fn exported(effect_mult: f64, mods: Vec<String>) -> ExportedBuff {
    ExportedBuff {
        effect_mult,
        is_mark: false,
        mods,
    }
}

/// Puts `buff` in `map` under `name`, and moves a buff of the name to `<name>_Debuff`
/// (`CalcPerform.lua:2597`).
fn insert_aura(map: &mut BTreeMap<String, ExportedBuff>, name: &str, buff: ExportedBuff) {
    if let Some(old) = map.remove(name) {
        map.insert(format!("{name}_Debuff"), old);
    }
    map.insert(name.to_owned(), buff);
}

/// The key of a debuff: `<name>_Debuff` when the auras have the name, else the name
/// (`CalcPerform.lua:2676`).
fn debuff_key(map: &BTreeMap<String, ExportedBuff>, name: &str) -> String {
    if map.contains_key(name) {
        format!("{name}_Debuff")
    } else {
        name.to_owned()
    }
}
