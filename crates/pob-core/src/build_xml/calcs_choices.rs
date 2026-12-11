//! The choices about a skill that the Calcs tab has apart from the main output.

use std::collections::BTreeMap;
use std::mem::swap;

use serde::{Deserialize, Serialize};

use super::{GemSpec, MinionChoice, SkillGroup};

/// The choices of the Calcs tab about the skill of a gem. Each field is the Calcs counterpart of
/// the field of [`GemSpec`] with the same name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalcsChoices {
    /// Selected part (`skillPartCalcs`).
    pub skill_part: Option<u32>,
    /// Selected minion and minion skill (`skillMinionCalcs`, `skillMinionSkillCalcs`).
    pub minion: MinionChoice,
    /// Selected item set of the minion (`skillMinionItemSetCalcs`).
    pub skill_minion_item_set: Option<u32>,
    /// Active mine count (`skillMineCountCalcs`).
    pub skill_mine_count: Option<u32>,
    /// Active stage count (`skillStageCountCalcs`).
    pub skill_stage_count: Option<u32>,
    /// Selected stat sets (`<StatSetCalcsIndex>`).
    pub stat_set_indexes: BTreeMap<String, u32>,
}

impl CalcsChoices {
    /// Returns whether nothing is selected.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl GemSpec {
    fn swap_calcs_choices(&mut self) {
        let calcs = &mut self.calcs;
        swap(&mut self.skill_part, &mut calcs.skill_part);
        swap(&mut self.minion, &mut calcs.minion);
        swap(
            &mut self.skill_minion_item_set,
            &mut calcs.skill_minion_item_set,
        );
        swap(&mut self.skill_mine_count, &mut calcs.skill_mine_count);
        swap(&mut self.skill_stage_count, &mut calcs.skill_stage_count);
        swap(&mut self.stat_set_indexes, &mut calcs.stat_set_indexes);
    }
}

impl SkillGroup {
    /// Exchanges the choices of the main output and of the Calcs tab.
    pub fn swap_calcs_choices(&mut self) {
        swap(
            &mut self.main_active_skill,
            &mut self.main_active_skill_calcs,
        );
        for gem in &mut self.gems {
            gem.swap_calcs_choices();
        }
    }
}
