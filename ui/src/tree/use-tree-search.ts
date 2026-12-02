import { useMemo, useState } from "react";
import type { TreeNodeView } from "../backend/types";

function nodeMatches(node: TreeNodeView, needle: string): boolean {
  return (
    node.name.toLowerCase().includes(needle) ||
    node.stats.some((line) => line.toLowerCase().includes(needle))
  );
}

/** Ids of the nodes whose name or stat lines contain the query, ignoring case. */
function useTreeSearch(nodes: readonly TreeNodeView[]): {
  query: string;
  handleQuery: (query: string) => void;
  matches: ReadonlySet<number>;
} {
  const [query, setQuery] = useState("");
  const matches = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (needle === "") {
      return new Set<number>();
    }
    return new Set(nodes.filter((node) => nodeMatches(node, needle)).map((node) => node.id));
  }, [nodes, query]);
  return { handleQuery: setQuery, matches, query };
}

export { useTreeSearch };
