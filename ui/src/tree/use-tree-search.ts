// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { useCallback, useMemo, useState } from "react";
import type { TreeNodeView } from "../backend/types";
import { findMatchingNodes } from "./tree-search";

interface SearchState {
  readonly query: string;
  /** Position in the matches of the node that Next selected. -1 means none. */
  readonly cursor: number;
}

interface TreeSearch {
  readonly query: string;
  readonly handleQuery: (query: string) => void;
  readonly handleClear: () => void;
  /** Selects the next match, wrapping around. Returns it, or `undefined` without matches. */
  readonly handleNext: () => TreeNodeView | undefined;
  readonly matches: ReadonlySet<number>;
  /** The id of the node that Next selected last. */
  readonly currentId: number | undefined;
}

const NO_MATCH_SELECTED = -1;
const EMPTY_SEARCH: SearchState = { cursor: NO_MATCH_SELECTED, query: "" };

/** Search of the tree nodes by name or stat line. See `findMatchingNodes` for the syntax. */
function useTreeSearch(nodes: readonly TreeNodeView[]): TreeSearch {
  const [state, setState] = useState(EMPTY_SEARCH);
  const found = useMemo(() => findMatchingNodes(nodes, state.query), [nodes, state.query]);
  const matches = useMemo(() => new Set(found.map((node) => node.id)), [found]);
  const handleQuery = useCallback((query: string) => {
    setState({ cursor: NO_MATCH_SELECTED, query });
  }, []);
  const handleClear = useCallback(() => {
    setState(EMPTY_SEARCH);
  }, []);
  const handleNext = useCallback((): TreeNodeView | undefined => {
    if (found.length === 0) {
      return undefined;
    }
    const cursor = (state.cursor + 1) % found.length;
    setState({ cursor, query: state.query });
    return found[cursor];
  }, [found, state]);
  return {
    currentId: found[state.cursor]?.id,
    handleClear,
    handleNext,
    handleQuery,
    matches,
    query: state.query,
  };
}

export { useTreeSearch };
