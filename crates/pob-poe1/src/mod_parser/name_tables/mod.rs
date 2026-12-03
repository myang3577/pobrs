//! Modifier name tables that follow `modNameList` in `ModParser.lua`, grouped by domain.

mod ailments;
mod effects;
mod flask;
mod recovery;
mod taken;

pub(super) use ailments::AILMENTS_NAMES;
pub(super) use effects::EFFECTS_NAMES;
pub(super) use flask::FLASK_NAMES;
pub(super) use recovery::{MINION_LIMIT_NAMES, PLACED_SKILL_NAMES, RECOVERY_NAMES};
pub(super) use taken::TAKEN_NAMES;
