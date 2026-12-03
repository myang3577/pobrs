// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TreeNodeView } from "../backend/types";

/** Alternatives of a query. Commas separate them. Words of one alternative must all match. */
function parseQuery(query: string): string[][] {
  return query
    .toLowerCase()
    .split(",")
    .map((alternative) => alternative.split(/\s+/u).filter((word) => word !== ""))
    .filter((words) => words.length > 0);
}

function nodeText(node: TreeNodeView): string {
  return [node.name, ...node.stats].join("\n").toLowerCase();
}

/**
 * The nodes whose name or stat lines match the query, in node order. Matching ignores case. A node
 * matches when it contains every word of at least one comma-separated alternative.
 */
function findMatchingNodes(nodes: readonly TreeNodeView[], query: string): TreeNodeView[] {
  const alternatives = parseQuery(query);
  if (alternatives.length === 0) {
    return [];
  }
  return nodes.filter((node) => {
    const text = nodeText(node);
    return alternatives.some((words) => words.every((word) => text.includes(word)));
  });
}

export { findMatchingNodes };
