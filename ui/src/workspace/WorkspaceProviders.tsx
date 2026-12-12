import type { BuildView, ViewStateChange } from "../backend/types";
import type { JSX, ReactNode } from "react";
import { DiffVisibilityProvider } from "../shared/diff-visibility/DiffVisibilityContext";
import type { ItemCardSource } from "../tabs/items/card/computed/item-cards";
import { ItemCardsProvider } from "../tabs/items/card/computed/ItemCardsProvider";
import type { Tab } from "./props";
import { ToastProvider } from "../shared/toasts/ToastProvider";
import type { Workbench } from "../state/use-workbench";
import { useCallback } from "react";

interface WorkspaceProvidersProps {
  readonly build: BuildView | undefined;
  /** The tab of the panel. */
  readonly tab: Tab;
  readonly queries: Pick<Workbench, "buildRevision" | "compareItem" | "itemCard" | "rankItems">;
  readonly onSetViewState: (change: ViewStateChange) => unknown;
  readonly children: ReactNode;
}

const NO_CARDS: ItemCardSource["cards"] = {};

interface DiffToggle {
  readonly shown: boolean;
  readonly handleChange: (shown: boolean) => void;
}

/** Whether the build shows the diffs on the tab. Without a build, diffs show. */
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
 * The diff toggle of the tab: the Tree tab has the toggle of the tree view, and the other tabs the
 * toggle of the items (`PassiveTreeView` and `ItemsTab` of upstream).
 */
function useDiffToggle(
  build: BuildView | undefined,
  tab: Tab,
  onSetViewState: (change: ViewStateChange) => unknown,
): DiffToggle {
  const tree = tab === "Tree";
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
  return { handleChange, shown: shownOn(build, tree) };
}

/**
 * State that the parts of all panels share. Ctrl or Cmd+D hides the stat diffs of previews. The
 * panels show toasts at the bottom left.
 */
function WorkspaceProviders({
  build,
  children,
  onSetViewState,
  queries,
  tab,
}: WorkspaceProvidersProps): JSX.Element {
  const diffs = useDiffToggle(build, tab, onSetViewState);
  return (
    <DiffVisibilityProvider key={tab} shown={diffs.shown} onChange={diffs.handleChange}>
      <ToastProvider>
        <ItemCardsProvider
          cards={build?.item_cards ?? NO_CARDS}
          compareItem={queries.compareItem}
          itemCard={queries.itemCard}
          rankItems={queries.rankItems}
          revision={queries.buildRevision}
        >
          {children}
        </ItemCardsProvider>
      </ToastProvider>
    </DiffVisibilityProvider>
  );
}

export { WorkspaceProviders };
