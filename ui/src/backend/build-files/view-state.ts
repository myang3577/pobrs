import type { BuildView, SavedTreeView, SavedViewState, ViewStateChange } from "../types";

/** The view state of a new build of upstream. */
const DEFAULT_VIEW_STATE: SavedViewState = {
  calcs: { buff_mode: "effective", show_minion: false, skill_number: 1 },
  show_item_stat_differences: true,
  tree_view: { search: "", show_stat_differences: true, zoom_level: 3, zoom_x: 0, zoom_y: 0 },
};

/** The tree view with a change of it. Another change leaves it as it is. */
function changedTreeView(view: SavedTreeView, change: ViewStateChange): SavedTreeView {
  if (change.kind === "tree_camera") {
    return { ...view, zoom_level: change.zoom_level, zoom_x: change.zoom_x, zoom_y: change.zoom_y };
  }
  if (change.kind === "tree_search") {
    return { ...view, search: change.search };
  }
  if (change.kind === "tree_stat_differences") {
    return { ...view, show_stat_differences: change.show };
  }
  return view;
}

/** The view state with a change. The collapsed sub-sections are not in it. */
function changedViewState(view: SavedViewState, change: ViewStateChange): SavedViewState {
  const tree_view = changedTreeView(view.tree_view, change);
  if (change.kind === "item_stat_differences") {
    return { ...view, show_item_stat_differences: change.show, tree_view };
  }
  if (change.kind === "calcs_skill") {
    const { buff_mode, show_minion, skill_number } = change;
    return { ...view, calcs: { buff_mode, show_minion, skill_number }, tree_view };
  }
  return { ...view, tree_view };
}

/** The build with a change of its view state. As in the desktop app, it is not an edit. */
function withViewChange(build: BuildView, change: ViewStateChange): BuildView {
  return { ...build, view_state: changedViewState(build.view_state, change) };
}

export { DEFAULT_VIEW_STATE, withViewChange };
