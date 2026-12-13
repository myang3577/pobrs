// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useCallback, useMemo, useState } from "react";
import type { SearchContext } from "./tree-search";
import type { TreeNodeView } from "../../backend/types";
import { findMatchingNodes } from "./tree-search";

interface SearchState {
  readonly query: string;
  /** Position in the matches of the node that Next or Prev selected. -1 means none. */
  readonly cursor: number;
}

/** Selects a neighbor match, wrapping around, and passes it to `onSelect`. */
type SearchStep = () => void;

interface TreeSearch {
  readonly query: string;
  readonly handleQuery: (query: string) => void;
  readonly handleClear: () => void;
  readonly handleNext: SearchStep;
  readonly handlePrev: SearchStep;
  readonly matches: ReadonlySet<number>;
  /** The id of the node that Next or Prev selected last. */
  readonly currentId: number | undefined;
}

const NO_MATCH_SELECTED = -1;
const EMPTY_SEARCH: SearchState = { cursor: NO_MATCH_SELECTED, query: "" };

interface TreeSearchOptions extends SearchContext {
  /** The search of the build when the tree opens. */
  readonly initialQuery?: string | undefined;
  /** Called with the match that Next or Prev selects, to center the view on it. */
  readonly onSelect?: ((node: TreeNodeView) => void) | undefined;
}

/** The cursor one step from `cursor`. Prev without a selection goes to the last match. */
function stepCursor(cursor: number, step: 1 | -1, count: number): number {
  if (cursor === NO_MATCH_SELECTED && step < 0) {
    return count - 1;
  }
  return (cursor + step + count) % count;
}

/** Search of the tree nodes. See `findMatchingNodes` for the syntax. */
function useTreeSearch(
  nodes: readonly TreeNodeView[],
  options: TreeSearchOptions = {},
): TreeSearch {
  const { allocated, clusterSockets, timeless, onSelect, initialQuery } = options;
  const [state, setState] = useState({ ...EMPTY_SEARCH, query: initialQuery ?? "" });
  const found = useMemo(
    () => findMatchingNodes(nodes, state.query, { allocated, clusterSockets, timeless }),
    [allocated, clusterSockets, nodes, state.query, timeless],
  );
  const matches = useMemo(() => new Set(found.map((node) => node.id)), [found]);
  const handleQuery = useCallback((query: string) => {
    setState({ cursor: NO_MATCH_SELECTED, query });
  }, []);
  const handleClear = useCallback(() => {
    setState(EMPTY_SEARCH);
  }, []);
  const step = useCallback(
    (offset: 1 | -1): void => {
      if (found.length === 0) {
        return;
      }
      const cursor = stepCursor(state.cursor, offset, found.length);
      setState({ cursor, query: state.query });
      const target = found[cursor];
      if (target !== undefined) {
        onSelect?.(target);
      }
    },
    [found, onSelect, state],
  );
  const handleNext = useCallback(() => {
    step(1);
  }, [step]);
  const handlePrev = useCallback(() => {
    step(-1);
  }, [step]);
  return {
    currentId: found[state.cursor]?.id,
    handleClear,
    handleNext,
    handlePrev,
    handleQuery,
    matches,
    query: state.query,
  };
}

export { useTreeSearch };
