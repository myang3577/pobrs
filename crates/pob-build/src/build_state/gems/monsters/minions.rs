//! The minions of a gem without a build.

use pob_data_gen::constants::GameConstants;
use pob_data_gen::game_data::{MinionDef, SkillDef};

use super::super::support_fit::granted_skills;
use super::skill_names;
use crate::GameData;

/// The base stats of a minion that a gem summons.
#[derive(Debug)]
pub struct GemMinion<'a> {
    /// The minion type.
    pub def: &'a MinionDef,
    /// Its level at the selected gem level.
    pub level: u32,
    /// Life with the gem’s modifiers, before other bonuses.
    pub life: f64,
    /// Minimum and maximum physical damage of its own weapon.
    pub damage: (f64, f64),
    /// The names of its skills.
    pub skills: Vec<String>,
}

impl GameData {
    /// The minions of all the skills of a gem, including the normal skill of a Vaal gem.
    pub fn gem_minions(&self, gem_id: &str, level: u32, quality: u32) -> Vec<GemMinion<'_>> {
        let Some(gem) = self.data.gem_by_id(gem_id) else {
            return Vec::new();
        };
        let mut seen = std::collections::HashSet::new();
        let mut minions = Vec::new();
        for skill in granted_skills(&self.data, gem) {
            for id in &skill.minion_list {
                if let Some(def) = self.data.minions.get(id)
                    && seen.insert(id)
                {
                    minions.push(self.gem_minion(skill, id, def, (level, quality)));
                }
            }
        }
        minions
    }

    fn gem_minion<'a>(
        &'a self,
        skill: &SkillDef,
        id: &str,
        def: &'a MinionDef,
        (level, quality): (u32, u32),
    ) -> GemMinion<'a> {
        let (level, life, damage) = match &self.constants {
            GameConstants::Poe1(constants) => {
                pob_poe1::calc::gem_minion_stats(skill, (level, quality), id, def, constants)
            }
            GameConstants::Poe2(constants) => {
                let level = pob_poe2::calc::summoned_minion_level(level, constants);
                let life = pob_poe2::calc::minion_base_life(def, level, constants).floor();
                let damage = pob_poe2::calc::minion_base_damage(def, level, false, constants);
                let life = life * (1.0 - def.energy_shield.unwrap_or_default());
                (level, life.round(), damage)
            }
        };
        GemMinion {
            def,
            level,
            life,
            damage,
            skills: skill_names(&self.data, def),
        }
    }
}
