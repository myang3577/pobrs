//! The view state of the active build that a save writes: the passive tree view, the stat
//! difference toggles, the skill, the options, and the sections of the Calcs tab, and the state of
//! the timeless jewel seed finder.

use crate::WorkbenchError;

use pob_app::AppError;
use pob_core::CalcMode;
use pob_core::build_xml::{BuildDocument, TimelessFinderState, TreeViewState};
use serde::{Deserialize, Serialize};

use crate::Workbench;

/// The view of the passive tree (`<TreeView>`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeViewportView {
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
    /// Whether `View Skill Details` (`SkillSelect` / `ViewSkillDetails`) is collapsed.
    #[serde(default)]
    pub skill_select_collapsed: bool,
}

/// The state of the timeless jewel seed finder (`<TimelessData>`), with upstream's numbers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelessFinderView {
    /// Jewel type, 1 to 11. `None` until the finder opens.
    pub jewel_type: Option<u32>,
    /// Conqueror in the list of the jewel type, from 1. For jewel types 1 to 6, 1 is `Any`.
    pub conqueror: Option<u32>,
    /// The first Devotion modifier of Militant Faith, from 1.
    pub devotion_variant1: u32,
    /// The second Devotion modifier of Militant Faith, from 1.
    pub devotion_variant2: u32,
    /// Jewel socket node. -1 is all sockets.
    pub socket: Option<i64>,
    /// Power stat of the fallback weights, from 1.
    pub fallback_weight_mode: Option<u32>,
    /// Whether only allocated passives count (`Filter Nodes`).
    pub socket_filter: bool,
    /// Whether a result sockets the jewel (`Socket Jewel`).
    pub socket_allocate: bool,
    /// Unallocated passives within this many points count too (`Node Distance`).
    pub socket_filter_distance: u32,
    /// Desired Legion passives, one per line: `id, weight, second weight, minimum weight`.
    pub search_list: Option<String>,
    /// Fallback Legion passives in the format of `search_list`.
    pub search_list_fallback: Option<String>,
}

impl TimelessFinderView {
    fn of(state: &TimelessFinderState) -> Self {
        Self {
            jewel_type: state.jewel_type,
            conqueror: state.conqueror,
            devotion_variant1: state.devotion_variants[0],
            devotion_variant2: state.devotion_variants[1],
            socket: state.socket,
            fallback_weight_mode: state.fallback_weight_mode,
            socket_filter: state.socket_filter,
            socket_allocate: state.socket_allocate,
            socket_filter_distance: state.socket_filter_distance,
            search_list: state.search_list.clone(),
            search_list_fallback: state.search_list_fallback.clone(),
        }
    }

    fn into_state(self) -> TimelessFinderState {
        TimelessFinderState {
            jewel_type: self.jewel_type,
            conqueror: self.conqueror,
            devotion_variants: [self.devotion_variant1, self.devotion_variant2],
            socket: self.socket,
            fallback_weight_mode: self.fallback_weight_mode,
            socket_filter: self.socket_filter,
            socket_allocate: self.socket_allocate,
            socket_filter_distance: self.socket_filter_distance,
            search_list: self.search_list,
            search_list_fallback: self.search_list_fallback,
            unmodelled: pob_core::build_xml::Unmodelled::default(),
        }
    }
}

/// The view state of a build.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ViewStateView {
    /// Passive tree viewport and display settings.
    pub tree_view: TreeViewportView,
    /// Whether item previews show the stat differences.
    pub show_item_stat_differences: bool,
    /// Selected calculation skill and collapsed sections.
    pub calcs: CalcsSkillView,
    /// Timeless Jewel finder settings.
    pub timeless: TimelessFinderView,
}

impl ViewStateView {
    pub(crate) fn of(doc: &BuildDocument) -> Self {
        let view = &doc.tree_view;
        Self {
            tree_view: TreeViewportView {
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
                skill_select_collapsed: doc
                    .calcs
                    .collapsed("SkillSelect", "ViewSkillDetails")
                    .unwrap_or(false),
            },
            timeless: TimelessFinderView::of(&doc.meta.timeless),
        }
    }
}

impl ViewStateView {
    /// Applies `change`, as a save writes it after [`Workbench::set_view_state`].
    pub fn apply(&mut self, change: &ViewStateChange) {
        match change {
            ViewStateChange::TreeCamera {
                zoom_level,
                zoom_x,
                zoom_y,
            } => {
                self.tree_view.zoom_level = *zoom_level;
                self.tree_view.zoom_x = *zoom_x;
                self.tree_view.zoom_y = *zoom_y;
            }
            ViewStateChange::TreeSearch { search } => self.tree_view.search.clone_from(search),
            ViewStateChange::TreeStatDifferences { show } => {
                self.tree_view.show_stat_differences = *show;
            }
            ViewStateChange::ItemStatDifferences { show } => {
                self.show_item_stat_differences = *show;
            }
            ViewStateChange::CalcsSkill(calcs) => {
                self.calcs.skill_number = calcs.skill_number;
                self.calcs.buff_mode = calcs.buff_mode;
                self.calcs.show_minion = calcs.show_minion;
            }
            ViewStateChange::CalcsSection {
                id,
                subsection,
                collapsed,
            } => {
                if id == "SkillSelect" && subsection == "ViewSkillDetails" {
                    self.calcs.skill_select_collapsed = *collapsed;
                }
            }
            ViewStateChange::TimelessFinder(finder) => self.timeless = finder.clone(),
        }
    }
}

/// A change of the view state.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ViewStateChange {
    /// The zoom and the position of the tree.
    TreeCamera {
        /// Tree zoom level.
        zoom_level: f64,
        /// Horizontal position of the tree viewport.
        zoom_x: f64,
        /// Vertical position of the tree viewport.
        zoom_y: f64,
    },
    /// Sets the passive tree search text.
    TreeSearch {
        /// Passive tree search text.
        search: String,
    },
    /// Sets whether the tree shows stat differences.
    TreeStatDifferences {
        /// Whether to show stat differences.
        show: bool,
    },
    /// Sets whether item previews show stat differences.
    ItemStatDifferences {
        /// Whether to show stat differences.
        show: bool,
    },
    /// Sets the selected skill in the Calcs view.
    CalcsSkill(CalcsSkillView),
    /// Sets the collapsed state of a Calcs section.
    CalcsSection {
        /// Section ID.
        id: String,
        /// Sub-section ID.
        subsection: String,
        /// Whether to collapse the section.
        collapsed: bool,
    },
    /// Sets the Timeless Jewel finder options.
    TimelessFinder(TimelessFinderView),
}

/// The state of the active build after a change of its view state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ViewStateChanged {
    /// Whether the build differs from its saved file. A change of the search of the tree or of
    /// the skill of the Calcs tab makes it unsaved.
    pub is_dirty: bool,
}

impl Workbench {
    /// Changes the view state of the active build. It is not an undo step.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn set_view_state(
        &self,
        change: ViewStateChange,
    ) -> Result<ViewStateChanged, WorkbenchError> {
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
            ViewStateChange::TimelessFinder(finder) => {
                state.set_timeless_finder(&finder.into_state())
            }
        }?;
        Ok(ViewStateChanged {
            is_dirty: state.is_dirty(),
        })
    }
}
