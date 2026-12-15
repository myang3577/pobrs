// Node sets are read-only here, but the rule does not accept `ReadonlySet`.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { SavedTreeViewProps, useTreeView } from "../toolbar/use-tree-view";
import type { SearchContext } from "./tree-search";
import type { Size } from "../tree-geometry";
import type { TreeNodeView } from "../../backend/types";
import { useSavedTreeView } from "../toolbar/use-tree-view";
import { useShownNodes } from "../path/locked-nodes";
import { useTreeSearch } from "./use-tree-search";

/** What the search and the saved view of a tree canvas depend on. */
interface TreeNavigationInput extends SearchContext {
  readonly nodes: readonly TreeNodeView[];
  readonly allocated: ReadonlySet<number>;
  readonly savedView: SavedTreeViewProps | undefined;
  /** Grows when another build replaces the build. */
  readonly buildGeneration: number | undefined;
  readonly controls: ReturnType<typeof useTreeView>;
  readonly size: Size;
}

interface TreeNavigation {
  readonly search: ReturnType<typeof useTreeSearch>;
  /** The nodes that show, for hit tests and search. */
  readonly shownNodes: readonly TreeNodeView[];
}

/** The search of the tree, and the view and search that the build saves. */
function useTreeNavigation(input: TreeNavigationInput): TreeNavigation {
  const { allocated, controls, nodes, savedView } = input;
  const shownNodes = useShownNodes(nodes, allocated);
  const search = useTreeSearch(shownNodes, {
    allocated,
    clusterSockets: input.clusterSockets,
    initialQuery: savedView?.state.search,
    onSelect: controls.handleCenterOn,
    timeless: input.timeless,
  });
  useSavedTreeView({
    generation: input.buildGeneration,
    nodes,
    query: search.query,
    saved: savedView,
    setQuery: search.handleQuery,
    setView: controls.setView,
    size: input.size,
    view: controls.view,
  });
  return { search, shownNodes };
}

export { useTreeNavigation };
export type { TreeNavigation, TreeNavigationInput };
