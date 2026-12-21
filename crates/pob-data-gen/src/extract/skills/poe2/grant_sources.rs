//! Item and passive sources of non-dropping gems.

use std::collections::BTreeSet;

use super::super::dat::{Dat, Row};

#[derive(Default)]
pub(super) struct GrantSources {
    item: BTreeSet<String>,
    tree: BTreeSet<String>,
}

impl GrantSources {
    pub(super) fn read(dat: &Dat) -> Result<Self, String> {
        let mut sources = Self::default();
        for table in ["ModGrantedSkills", "CharacterSkillDisplayMods"] {
            for row in dat.rows(table)? {
                if let Some(gem) = row.link("SkillGem", "SkillGems")? {
                    add_gem(&mut sources.item, gem)?;
                }
            }
        }
        for row in dat.rows("ItemInherentSkills")? {
            for gem in row.links("Skill", "SkillGems")? {
                add_gem(&mut sources.item, gem)?;
            }
        }
        for row in dat.rows("PassiveSkills")? {
            if let Some(gem) = row.link("GrantedSkill", "SkillGems")? {
                add_gem(&mut sources.tree, gem)?;
            }
        }
        Ok(sources)
    }

    /// A skill that has both kinds of source needs an explicit `#from`.
    pub(super) fn source(&self, skill: &str) -> Option<&'static str> {
        match (self.item.contains(skill), self.tree.contains(skill)) {
            (true, false) => Some("item"),
            (false, true) => Some("tree"),
            _ => None,
        }
    }
}

fn add_gem(skills: &mut BTreeSet<String>, gem: Row<'_>) -> Result<(), String> {
    if gem.int("Tier")? == 0 {
        for effect in gem.links("GemEffects", "GemEffects")? {
            if let Some(granted) = effect.link("GrantedEffect", "GrantedEffects")? {
                skills.insert(granted.str("Id")?);
            }
            skills.extend(effect.link_ids("AdditionalGrantedEffects", "GrantedEffects")?);
        }
    }
    Ok(())
}
