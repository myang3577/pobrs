//! The view state of the active build that a save writes: the passive tree view, the stat
//! difference toggles, and the skill, the options, and the sections of the Calcs tab.

use pob_app::AppError;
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
    /// The zoom and the position of the tree.
    TreeCamera {
        zoom_level: f64,
        zoom_x: f64,
        zoom_y: f64,
    },
    TreeSearch {
        search: String,
    },
    TreeStatDifferences {
        show: bool,
    },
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

/// The state of the active build after a change of its view state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ViewStateChanged {
    /// Whether the build differs from its saved file. A change of the search of the tree or of
    /// the skill of the Calcs tab makes it unsaved.
    pub is_dirty: bool,
}

impl DesktopState {
    /// Changes the view state of the active build. It is not an undo step.
    pub(crate) fn set_view_state(
        &self,
        change: ViewStateChange,
    ) -> Result<ViewStateChanged, String> {
        let mut state = self.lock()?;
        let tree_view = state.active_build().map(|doc| doc.tree_view.clone());
        let tree_view = |update: &dyn Fn(&mut TreeViewState)| {
            let mut view = tree_view.clone().ok_or(AppError::NoActiveBuild)?;
            update(&mut view);
            Ok::<_, AppError>(view)
        };
        match change {
            ViewStateChange::TreeCamera {
                zoom_level,
                zoom_x,
                zoom_y,
            } => tree_view(&|view| {
                (view.zoom_level, view.zoom_x, view.zoom_y) = (zoom_level, zoom_x, zoom_y);
            })
            .and_then(|view| state.set_tree_view(&view)),
            ViewStateChange::TreeSearch { search } => {
                tree_view(&|view| view.search.clone_from(&search))
                    .and_then(|view| state.set_tree_view(&view))
            }
            ViewStateChange::TreeStatDifferences { show } => {
                tree_view(&|view| view.show_stat_differences = show)
                    .and_then(|view| state.set_tree_view(&view))
            }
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
        .map_err(|err| err.to_string())?;
        Ok(ViewStateChanged {
            is_dirty: state.is_dirty(),
        })
    }
}

#[tauri::command]
pub(crate) async fn set_view_state(
    change: ViewStateChange,
    state: State<'_, DesktopState>,
) -> Result<ViewStateChanged, String> {
    run_blocking(state, move |desktop| desktop.set_view_state(change)).await
}
