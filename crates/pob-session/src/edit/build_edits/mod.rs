//! Batches of build edits, as agents send them: a what-if calculation on a copy of the build,
//! and a change of the build as one undo step.

mod allocate;
#[cfg(test)]
mod allocate_tests;
mod apply;
#[cfg(test)]
mod tests;

use pob_build::{BuildError, BuildState, PreviewStatDelta};
use schemars::JsonSchema;
use serde::Deserialize;

pub(crate) use apply::{group_index, skill_group};

use crate::{BuildRevision, BuildSession, SessionError};

/// An edit of a build. Each edit runs an existing edit of the app.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum BuildEdit {
    /// Allocates passive nodes of the active tree spec in the main tree, each with the shortest
    /// path to it from the allocated nodes, as a click on the node in the Tree tab. Fails when no
    /// path reaches a node.
    AllocateNodes {
        /// The nodes, by ID or by name.
        nodes: Vec<NodeRef>,
    },
    /// Removes allocated passive nodes, and the nodes that lose their link to the class start.
    DeallocateNodes {
        /// The nodes, by ID or by name.
        nodes: Vec<NodeRef>,
    },
    /// Sets the character level.
    SetLevel {
        /// Character level, from 1 to 100.
        level: u32,
    },
    /// Sets the class, and the ascendancy of the new class.
    SetClass {
        /// Name of the class.
        class: String,
        /// Name of the ascendancy. `null` for none.
        ascendancy: Option<String>,
    },
    /// Sets the ascendancy of the class of the build.
    SetAscendancy {
        /// Name of the ascendancy. `null` for none.
        ascendancy: Option<String>,
    },
    /// Sets the bandit and Pantheon choices of a Path of Exile 1 build. A missing field stays;
    /// `"None"` clears a choice.
    SetCharacterChoices {
        /// Bandit: `Alira`, `Kraityn`, `Oak`, or `None` to kill all.
        bandit: Option<String>,
        /// Major Pantheon god.
        pantheon_major: Option<String>,
        /// Minor Pantheon god.
        pantheon_minor: Option<String>,
    },
    /// Adds an empty skill group at the end of the active skill set.
    AddSkillGroup {
        /// Label of the group. Give one to refer to the group in a later edit.
        label: Option<String>,
        /// Item slot of the group, for example `Weapon 1` or `Body Armour`.
        slot: Option<String>,
    },
    /// Removes a skill group.
    RemoveSkillGroup {
        /// The group.
        group: GroupRef,
    },
    /// Adds a gem at the end of a skill group, with the default level and quality of the build.
    AddGem {
        /// The group.
        group: GroupRef,
        /// Name of the gem.
        gem: String,
    },
    /// Removes a gem from a skill group.
    RemoveGem {
        /// The group.
        group: GroupRef,
        /// 1-based position of the gem in the group.
        gem: u32,
    },
    /// Replaces a gem of a skill group with another gem.
    ReplaceGem {
        /// The group.
        group: GroupRef,
        /// 1-based position of the gem in the group.
        gem: u32,
        /// Name of the new gem.
        with: String,
    },
    /// Sets the level, the quality, or whether a gem is enabled. A missing field stays.
    SetGem {
        /// The group.
        group: GroupRef,
        /// 1-based position of the gem in the group.
        gem: u32,
        /// Gem level.
        level: Option<u32>,
        /// Gem quality.
        quality: Option<u32>,
        /// Whether the gem is enabled.
        enabled: Option<bool>,
    },
    /// Makes a skill group the main skill group, which the stats calculate.
    SetMainSkill {
        /// The group.
        group: GroupRef,
    },
    /// Equips an item in a slot of the active item set.
    EquipItem {
        /// Slot, for example `Ring 1` or `Weapon 1`.
        slot: String,
        /// Item text in the format of Path of Building or of the game.
        item_text: String,
    },
    /// Removes the item from a slot of the active item set.
    UnequipSlot {
        /// Slot, for example `Ring 1`.
        slot: String,
    },
    /// Sets a configuration option of the active config set.
    SetConfig {
        /// ID of the option, for example `enemyIsBoss`.
        key: String,
        /// The value: a boolean, a number, or a text. `null` removes the option.
        value: Option<ConfigEditValue>,
    },
    /// Replaces the custom modifier blocks of the active config set.
    SetCustomModifiers {
        /// The blocks.
        blocks: Vec<CustomModifierBlock>,
    },
    /// Replaces the notes of the build.
    SetNotes {
        /// The notes. Empty notes remove them.
        notes: String,
    },
}

impl BuildEdit {
    /// The name of the edit, as in `op`.
    #[must_use]
    pub const fn op(&self) -> &'static str {
        match self {
            Self::AllocateNodes { .. } => "allocate_nodes",
            Self::DeallocateNodes { .. } => "deallocate_nodes",
            Self::SetLevel { .. } => "set_level",
            Self::SetClass { .. } => "set_class",
            Self::SetAscendancy { .. } => "set_ascendancy",
            Self::SetCharacterChoices { .. } => "set_character_choices",
            Self::AddSkillGroup { .. } => "add_skill_group",
            Self::RemoveSkillGroup { .. } => "remove_skill_group",
            Self::AddGem { .. } => "add_gem",
            Self::RemoveGem { .. } => "remove_gem",
            Self::ReplaceGem { .. } => "replace_gem",
            Self::SetGem { .. } => "set_gem",
            Self::SetMainSkill { .. } => "set_main_skill",
            Self::EquipItem { .. } => "equip_item",
            Self::UnequipSlot { .. } => "unequip_slot",
            Self::SetConfig { .. } => "set_config",
            Self::SetCustomModifiers { .. } => "set_custom_modifiers",
            Self::SetNotes { .. } => "set_notes",
        }
    }
}

/// A passive node, by ID or by name. A name must name one node, ignoring case.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum NodeRef {
    /// ID of the node.
    Id(u32),
    /// Name of the node.
    Name(String),
}

/// A skill group of the active skill set. The edit fails when the group at `index` has another
/// label, so that an edit does not change a group that moved.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GroupRef {
    /// 1-based position of the group.
    pub index: u32,
    /// Label of the group: its own label, or the names of its active skills.
    pub label: String,
}

/// The value of a configuration option.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum ConfigEditValue {
    /// The value of a check box.
    Bool(bool),
    /// The value of a number field.
    Number(f64),
    /// The value of a list or a text field.
    Text(String),
}

/// A custom modifier block of the config.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CustomModifierBlock {
    /// Title of the block.
    pub title: String,
    /// Whether the calculation uses the block.
    pub enabled: bool,
    /// Modifier lines, one on each line.
    pub text: String,
}

/// The result of a batch of edits.
#[derive(Debug, Clone, PartialEq)]
pub struct EditedBuild {
    /// Version of the build: after the edits when they changed it, or the version that a what-if
    /// calculation compared with.
    pub revision: BuildRevision,
    /// The changes of the sidebar stats that the edits make.
    pub changes: Vec<PreviewStatDelta>,
}

impl BuildSession {
    /// Calculates the stat changes of `edits` on a copy of the active build. The build does not
    /// change.
    ///
    /// # Errors
    ///
    /// Returns an error if the game data of the build is not loaded, an edit fails, or the
    /// calculation fails.
    pub fn evaluate_edits(&self, edits: &[BuildEdit]) -> Result<EditedBuild, SessionError> {
        let (mut copy, before, revision) = {
            let state = self.lock()?;
            let before = calculated(&state)?;
            (
                state.copy_active_build()?,
                before,
                BuildRevision::of(&state),
            )
        };
        apply::apply_edits(&mut copy, edits)?;
        Ok(EditedBuild {
            revision,
            changes: copy.stat_changes_since(&before)?,
        })
    }

    /// Applies `edits` to the active build as one undo step, if the build is still at the
    /// version `expected`. When an edit fails, the build does not change.
    ///
    /// # Errors
    ///
    /// Returns [`SessionError::BuildChanged`] if the build is not at `expected`, or an error if
    /// the game data of the build is not loaded, an edit fails, or the calculation fails.
    pub fn apply_edits(
        &self,
        edits: &[BuildEdit],
        expected: BuildRevision,
    ) -> Result<EditedBuild, SessionError> {
        let mut state = self.lock()?;
        let current = BuildRevision::of(&state);
        if current != expected {
            return Err(SessionError::BuildChanged { expected, current });
        }
        let before = calculated(&state)?;
        apply::apply_edits(&mut state, edits)?;
        Ok(EditedBuild {
            revision: BuildRevision::of(&state),
            changes: state.stat_changes_since(&before)?,
        })
    }
}

/// The calculation of the active build of `state`.
fn calculated(state: &BuildState) -> Result<pob_build::UnifiedCalcOutput, SessionError> {
    let game = state.active_build().ok_or(BuildError::NoActiveBuild)?.game;
    Ok(state
        .evaluate_active_build()?
        .ok_or(BuildError::GameDataNotLoaded(game))?)
}
