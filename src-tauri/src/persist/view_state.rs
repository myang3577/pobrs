//! The view state of the active build that a save writes: the passive tree view, the stat
//! difference toggles, and the skill, the options, and the sections of the Calcs tab.

use pob_core::CalcMode;
use pob_core::build_xml::{BuildDocument, TreeViewState};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::{DesktopState, run_blocking};

/// The view of the passive tree (`<TreeView>`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeViewView {
    /// Zoom step: the zoom is `1.2 ^ zoom_level`.
    pub zoom_level: f64,
    /// Horizontal offset of the tree center from the view center, in pixels.
    pub zoom_x: f64,
    /// Vertical offset of the tree center from the view center, in pixels.
    pub zoom_y: f64,
    /// Text of the search box.
    pub search: String,
    /// Whether node previews show the stat differences.
    pub show_stat_differences: bool,
}

/// The skill and the options of the Calcs tab (`<Calcs>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalcsSkillView {
    /// 1-based skill group.
    pub skill_number: u32,
    /// Effects that the tab includes.
    pub buff_mode: CalcMode,
    /// Whether the tab shows the minion of the skill.
    pub show_minion: bool,
}

/// The view state of a build.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ViewStateView {
    pub tree_view: TreeViewView,
    /// Whether item previews show the stat differences.
    pub show_item_stat_differences: bool,
    pub calcs: CalcsSkillView,
}

impl ViewStateView {
    pub(crate) fn of(doc: &BuildDocument) -> Self {
        let view = &doc.tree_view;
        Self {
            tree_view: TreeViewView {
                zoom_level: view.zoom_level,
                zoom_x: view.zoom_x,
                zoom_y: view.zoom_y,
                search: view.search.clone(),
                show_stat_differences: view.show_stat_differences,
            },
            show_item_stat_differences: doc.show_item_stat_differences,
            calcs: CalcsSkillView {
                skill_number: doc.calcs.skill_number,
                buff_mode: doc.calcs.buff_mode,
                show_minion: doc.calcs.show_minion.unwrap_or(false),
            },
        }
    }
}

/// A change of the view state.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum ViewStateChange {
    TreeView(TreeViewView),
    ItemStatDifferences {
        show: bool,
    },
    CalcsSkill(CalcsSkillView),
    CalcsSection {
        /// Section ID.
        id: String,
        /// Sub-section ID.
        subsection: String,
        collapsed: bool,
    },
}

impl DesktopState {
    /// Changes the view state of the active build. It does not make the build unsaved.
    pub(crate) fn set_view_state(&self, change: ViewStateChange) -> Result<(), String> {
        let mut state = self.lock()?;
        match change {
            ViewStateChange::TreeView(view) => state.set_tree_view(&TreeViewState {
                zoom_level: view.zoom_level,
                zoom_x: view.zoom_x,
                zoom_y: view.zoom_y,
                search: view.search,
                show_stat_differences: view.show_stat_differences,
                ..TreeViewState::default()
            }),
            ViewStateChange::ItemStatDifferences { show } => state.set_item_stat_differences(show),
            ViewStateChange::CalcsSkill(calcs) => {
                state.set_calcs_skill(calcs.skill_number, calcs.buff_mode, calcs.show_minion)
            }
            ViewStateChange::CalcsSection {
                id,
                subsection,
                collapsed,
            } => state.set_calcs_section_collapsed(&id, &subsection, collapsed),
        }
        .map_err(|err| err.to_string())
    }
}

#[tauri::command]
pub(crate) async fn set_view_state(
    change: ViewStateChange,
    state: State<'_, DesktopState>,
) -> Result<(), String> {
    run_blocking(state, move |desktop| desktop.set_view_state(change)).await
}
