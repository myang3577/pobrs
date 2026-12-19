//! What the sidebar and the Calcs tab show of a calculation, by the display lists of upstream.

mod actor;
mod breakdown_index;
mod breakdown_view;
mod calcs;
#[cfg(test)]
mod calcs_tests;
mod comparison;
mod mod_table;
mod mod_table_tags;
#[cfg(test)]
mod mod_table_tests;
mod sidebar;
#[cfg(test)]
mod sidebar_tests;
mod skill_messages;
mod warnings;
#[cfg(test)]
mod warnings_tests;

use std::collections::HashMap;

use pob_core::mod_db::{ModQuery, ModQueryResult};

use super::UnifiedCalcOutput;
use actor::Actor;

pub(super) use breakdown_index::breakdown_cell;
pub use breakdown_view::{
    BreakdownCellTooltip, BreakdownCellView, BreakdownColumnView, BreakdownTableView, BreakdownView,
};
pub use calcs::{CalcCellView, CalcRowView, CalcSectionView, CalcSubSectionView, TextSpan};
pub(super) use calcs::{CalcSections, CellBreakdown, CellPart};
pub(crate) use comparison::stat_deltas;
pub(super) use mod_table::{ModTableSpec, mod_section_table};
pub use sidebar::{SidebarBlocks, SidebarRow, SidebarView, sidebar_view};
pub use skill_messages::SkillMessages;

/// The sections of the Calcs tab for a calculation. `show_minion` shows the minion of the skill.
pub(super) fn calc_sections<'a>(
    output: &'a UnifiedCalcOutput,
    show_minion: bool,
    mods: HashMap<&'a ModQuery, &'a ModQueryResult>,
) -> CalcSections<'a> {
    let player = Actor::player(output);
    let minion = Actor::minion(output);
    CalcSections {
        game: output.game,
        actor: minion.filter(|_| show_minion).unwrap_or(player),
        player,
        minion,
        mods,
    }
}
