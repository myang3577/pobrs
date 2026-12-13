//! The buffs that a build exports for party members, with "Export Support" on (upstream
//! `buffExports` of `CalcPerform.lua`). A build without it collects nothing.

mod finish;
mod lines;
mod minion;
mod rules;
mod skill_buffs;
mod warcry;

use std::collections::BTreeMap;

use pob_core::build_xml::{ExportedBuff, PartyExports};
use pob_core::mod_db::{EvalConfig, ModDB, ModType, ModValue};
use pob_data_gen::game_data::SkillLevelDef;

pub(in crate::calc) use self::finish::finish;
use self::lines::ExportMod;
use self::rules::SkillContext;
use crate::calc::setup::Env;
use crate::calc::skill::{GlobalMod, SkillSetup};

/// A buff that the build exports, with its modifiers.
#[derive(Debug, Clone)]
struct Exported {
    effect_mult: f64,
    is_mark: bool,
    mods: Vec<ExportMod>,
}

impl Exported {
    const fn new(effect_mult: f64, mods: Vec<ExportMod>) -> Self {
        Self {
            effect_mult,
            is_mark: false,
            mods,
        }
    }

    /// `mergeBuff`: a modifier of the same parameters keeps the higher value.
    fn merge(&mut self, new: ExportMod) {
        if new.m.mod_type != ModType::List
            && let Some(old) = self.mods.iter_mut().find(|old| {
                old.m.name == new.m.name
                    && old.m.mod_type == new.m.mod_type
                    && old.m.flags == new.m.flags
                    && old.m.keyword_flags == new.m.keyword_flags
                    && old.tags == new.tags
            })
        {
            if let (ModValue::Number(a), ModValue::Number(b)) = (&old.m.value, &new.m.value)
                && b > a
            {
                *old = new;
            }
            return;
        }
        self.mods.push(new);
    }

    fn into_buff(self) -> ExportedBuff {
        ExportedBuff {
            effect_mult: self.effect_mult,
            is_mark: self.is_mark,
            mods: self.mods.iter().map(ExportMod::line).collect(),
        }
    }
}

/// The buffs that the skills of the build export, by box.
#[derive(Debug, Default)]
pub(in crate::calc) struct SkillExports {
    auras: BTreeMap<String, Exported>,
    other_effects: BTreeMap<String, Exported>,
    curses: BTreeMap<String, Exported>,
    warcries: BTreeMap<String, Exported>,
    links: BTreeMap<String, Exported>,
}

/// A skill and the setup of its buffs.
pub(super) struct ExportedSkill<'a> {
    pub(super) skill_db: &'a ModDB<'a>,
    pub(super) cfg: &'a EvalConfig,
    pub(super) setup: &'a SkillSetup,
    pub(super) level_def: Option<&'a SkillLevelDef>,
}

impl SkillExports {
    /// Exports the buffs of a skill with the global modifiers `globals`. A buff that the skill
    /// makes in the calculation, such as that of the Purple Flames, is apart from the others.
    pub(super) fn add_skill(
        &mut self,
        env: &Env<'_>,
        skill: &ExportedSkill<'_>,
        globals: &[GlobalMod],
        made: Option<&GlobalMod>,
    ) {
        let ctx = SkillContext {
            env,
            skill_db: skill.skill_db,
            cfg: skill.cfg,
            setup: skill.setup,
            level_def: skill.level_def,
        };
        let mut buffs = skill_buffs::skill_buffs(globals, skill.skill_db, skill.cfg);
        buffs.extend(skill_buffs::skill_buffs(
            made.map_or(&[], std::slice::from_ref),
            skill.skill_db,
            skill.cfg,
        ));
        self.add_buffs(&ctx, &buffs);
    }

    /// The exports of the skills, without the boxes that the end of the calculation fills.
    pub(super) fn into_party_exports(self) -> PartyExports {
        let convert = |map: BTreeMap<String, Exported>| {
            map.into_iter()
                .map(|(name, buff)| (name, buff.into_buff()))
                .collect()
        };
        PartyExports {
            auras: convert(self.auras),
            other_effects: convert(self.other_effects),
            curses: convert(self.curses),
            warcries: convert(self.warcries),
            links: convert(self.links),
            ..PartyExports::default()
        }
    }
}
