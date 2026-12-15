// Node ids read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import type { ConnectorTintState } from "./connector-tint";
import type { TreeGraphView } from "../../../backend/types";
import { UNSEEN_PATH_ID } from "../../../tree/path/locked-nodes";
import { connectorTints } from "./connector-tint";
import { treeNode } from "../sprite-fixtures";

function ascendancyNode(id: number, name: string): ReturnType<typeof treeNode> {
  return treeNode(id, { ascendancy: true, ascendancy_name: name });
}

const MAIN = treeNode(1);
const ORACLE = treeNode(2, { unlock_nodes: [UNSEEN_PATH_ID] });
const LICH = ascendancyNode(3, "Lich");
const ORACLE_ASCENDANCY = ascendancyNode(4, "Oracle");

const GRAPH: TreeGraphView = {
  // Abyssal Lich replaces Lich, and its nodes have the name of Lich.
  ascendancies: [{ class_name: "Witch", kind: "class", name: "Abyssal Lich", node_name: "Lich" }],
  edges: [],
  nodes: [MAIN, ORACLE, LICH, ORACLE_ASCENDANCY],
  version: "1_0",
};

function tints(state: Partial<ConnectorTintState>): readonly (string | undefined)[] {
  const tintOf = connectorTints({ graph: GRAPH, ...state });
  return [tintOf(MAIN, MAIN), tintOf(MAIN, ORACLE), tintOf(LICH, LICH)];
}

describe(connectorTints, () => {
  it("fades the connectors of the ascendancies that are not the build's own", () => {
    expect(tints({ ascendancyName: "Lich" })).toStrictEqual([undefined, undefined, undefined]);
    expect(tints({ ascendancyName: "Abyssal Lich" })).toStrictEqual([
      undefined,
      undefined,
      undefined,
    ]);
    expect(tints({ ascendancyName: "Infernalist" })).toStrictEqual([
      undefined,
      undefined,
      "inactiveGray",
    ]);
    expect(tints({})).toStrictEqual([undefined, undefined, "inactiveGray"]);
  });

  it("draws green the main tree connectors of the nodes that the Unseen Path unlocks", () => {
    const tintOf = connectorTints({ ascendancyName: "Oracle", graph: GRAPH, unseenPathTint: true });

    expect([
      tintOf(MAIN, MAIN),
      tintOf(MAIN, ORACLE),
      tintOf(ORACLE, MAIN),
      tintOf(ORACLE_ASCENDANCY, ORACLE_ASCENDANCY),
      tintOf(LICH, LICH),
    ]).toStrictEqual([undefined, "brightGreen", "brightGreen", undefined, "inactiveGray"]);
  });
});
