import type { BuildView, ViewStateChange } from "../../backend/types";
import type { JSX, ReactNode } from "react";
import { DiffVisibilityProvider } from "./DiffVisibilityContext";
import { useCallback } from "react";

interface BuildDiffVisibilityProps {
  readonly build: BuildView | undefined;
  /** Whether the panel is the Tree tab, which has the toggle of the tree view. */
  readonly tree: boolean;
  readonly onSetViewState: (change: ViewStateChange) => unknown;
  readonly children: ReactNode;
}

/** Whether the build shows the diffs of the panel. Without a build, diffs show. */
function shownOn(build: BuildView | undefined, tree: boolean): boolean {
  const view = build?.view_state;
  if (view === undefined) {
    return true;
  }
  if (tree) {
    return view.tree_view.show_stat_differences;
  }
  return view.show_item_stat_differences;
}

/**
 * The diff visibility of the build on a panel: the Tree tab has the toggle of the tree view, and
 * the other tabs the toggle of the items (`PassiveTreeView` and `ItemsTab` of upstream). A toggle
 * goes to the build, so that a save writes it.
 */
function BuildDiffVisibility({
  build,
  tree,
  onSetViewState,
  children,
}: BuildDiffVisibilityProps): JSX.Element {
  const handleChange = useCallback(
    (show: boolean) => {
      if (tree) {
        onSetViewState({ kind: "tree_stat_differences", show });
        return;
      }
      onSetViewState({ kind: "item_stat_differences", show });
    },
    [onSetViewState, tree],
  );
  return (
    <DiffVisibilityProvider shown={shownOn(build, tree)} onChange={handleChange}>
      {children}
    </DiffVisibilityProvider>
  );
}

export { BuildDiffVisibility };
