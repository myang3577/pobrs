// Node and item IDs read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// The view has `null` for an empty socket.
/* oxlint-disable unicorn/no-null */

import { describe, expect, it } from "vitest";
import { itemsTabSockets } from "./tree-sockets";

const OUTER = { item_id: 1, item_title: "Large Cluster Jewel", node_id: 2491, node_name: "Large" };
const CHILD = { item_id: 2, item_title: "Medium Cluster Jewel", node_id: 29_712, node_name: "M" };
const SYNTHETIC = { item_id: 3, item_title: "Cobalt Jewel", node_id: 65_536 + 7, node_name: "J" };
const EMPTY = { item_id: null, item_title: null, node_id: 26_725, node_name: "Jewel Socket" };

describe(itemsTabSockets, () => {
  it("keeps the sockets of the base tree and drops cluster jewel sockets with synthetic IDs", () => {
    const ids = itemsTabSockets([OUTER, EMPTY, CHILD, SYNTHETIC]).map((socket) => socket.node_id);
    expect(ids).toStrictEqual([2491, 26_725, 29_712]);
  });
});
