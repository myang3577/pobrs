//! The buffs of a skill, as `CalcActiveSkill.lua:1058-1133` makes `buffList`: the `GlobalEffect`
//! modifiers by type and name, without those whose `modCond` is false.

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType, ModValue};
use pob_data_gen::constants::StatTag;

use super::lines::{ExportMod, tags_text};
use crate::calc::skill::GlobalMod;

/// A buff of a skill. The first modifier sets its settings.
pub(super) struct SkillBuff<'a> {
    pub(super) effect_type: &'a str,
    pub(super) name: &'a str,
    pub(super) first: &'a GlobalMod,
    pub(super) mods: Vec<ExportMod>,
    /// The data tags of each modifier of `mods`.
    pub(super) raw_tags: Vec<&'a [StatTag]>,
}

impl SkillBuff<'_> {
    /// A field of the `GlobalEffect` tag of the first modifier.
    pub(super) fn field(&self, name: &str) -> Option<&serde_json::Value> {
        global_tag(&self.first.raw_tags)?.fields.get(name)
    }

    /// Whether a field of the `GlobalEffect` tag of the first modifier is set.
    pub(super) fn has(&self, name: &str) -> bool {
        self.field(name)
            .is_some_and(|value| !matches!(value, serde_json::Value::Bool(false)))
    }
}

pub(super) fn global_tag(tags: &[StatTag]) -> Option<&StatTag> {
    tags.iter().find(|tag| tag.tag_type == "GlobalEffect")
}

/// The modifier of a buff, with the value that upstream keeps.
pub(super) fn export_mod(gm: &GlobalMod) -> ExportMod {
    let mut m = gm.modifier.clone();
    if let Some(number) = gm.flag_number {
        m.value = ModValue::Number(number);
    }
    // The data tags replace the typed tags, so the `Unscalable` and `GlobalEffect` tags go.
    m.tags.clear();
    ExportMod {
        m,
        tags: Some(tags_text(&gm.raw_tags)),
    }
}

fn same_params(a: &ExportMod, b: &ExportMod) -> bool {
    a.m.name == b.m.name
        && a.m.mod_type == b.m.mod_type
        && a.m.flags == b.m.flags
        && a.m.keyword_flags == b.m.keyword_flags
        && a.tags == b.tags
}

impl<'a> SkillBuff<'a> {
    /// Adds a modifier. A modifier of the same parameters adds its value to a `BASE` or `INC`
    /// modifier.
    fn add_mod(&mut self, gm: &'a GlobalMod) {
        let new = export_mod(gm);
        let existing = self
            .mods
            .iter_mut()
            .find(|m| same_params(m, &new) && matches!(m.m.mod_type, ModType::Base | ModType::Inc));
        if let Some(existing) = existing
            && let (ModValue::Number(old), ModValue::Number(add)) =
                (&existing.m.value, &new.m.value)
        {
            existing.m.value = ModValue::Number(old + add);
            return;
        }
        self.mods.push(new);
        self.raw_tags.push(&gm.raw_tags);
    }
}

/// The buffs of the global modifiers of a skill, in order of their first modifier.
pub(super) fn skill_buffs<'a>(
    globals: &'a [GlobalMod],
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
) -> Vec<SkillBuff<'a>> {
    let mut buffs: Vec<SkillBuff<'a>> = Vec::new();
    for gm in globals {
        let mod_cond = global_tag(&gm.raw_tags)
            .and_then(|tag| tag.fields.get("modCond"))
            .and_then(serde_json::Value::as_str);
        if mod_cond.is_some_and(|cond| !skill_db.get_condition(cond, cfg)) {
            continue;
        }
        let index = buffs
            .iter()
            .position(|b| b.effect_type == gm.effect_type && b.name == gm.effect_name);
        let index = index.unwrap_or_else(|| {
            buffs.push(SkillBuff {
                effect_type: &gm.effect_type,
                name: &gm.effect_name,
                first: gm,
                mods: Vec::new(),
                raw_tags: Vec::new(),
            });
            buffs.len() - 1
        });
        buffs[index].add_mod(gm);
    }
    buffs
}
