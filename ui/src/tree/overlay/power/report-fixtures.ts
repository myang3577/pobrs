// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.
/* oxlint-disable unicorn/no-null */

// Node IDs, powers, and points read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { NodePowerEntry, NodePowerResult, TreeNodeView } from "../../../backend/types";

function makeNode(id: number, name: string, kind: TreeNodeView["kind"]): TreeNodeView {
  return {
    ascendancy: false,
    ascendancy_name: null,
    granted_skills: [],
    id,
    kind,
    mastery_effects: [],
    name,
    stats: [],
    unsupported_lines: [],
    x: id * 10,
    y: id * 20,
  };
}

function powerEntry(
  nodeId: number,
  power: number,
  overrides: Partial<NodePowerEntry>,
): NodePowerEntry {
  const points = overrides.points ?? 1;
  const perPoint = overrides.per_point ?? power / (points ?? 1);
  return {
    allocated: false,
    defence: null,
    mastery_effect: null,
    node_id: nodeId,
    per_point: perPoint,
    per_point_text: String(perPoint),
    points,
    power,
    power_text: String(power),
    ...overrides,
  };
}

const FAR = makeNode(1, "Far Notable", "notable");
const MASTERY: TreeNodeView = {
  ...makeNode(5, "Life Mastery", "mastery"),
  mastery_effects: [
    { id: 51, stats: ["+50 to maximum Life", "10% increased Life"], unsupported_lines: [] },
  ],
};
const NODES: readonly TreeNodeView[] = [
  FAR,
  makeNode(2, "Near Keystone", "keystone"),
  makeNode(3, "Small", "normal"),
  makeNode(4, "Taken", "notable"),
  MASTERY,
  { ...makeNode(6, "Ascendant", "notable"), ascendancy: true, ascendancy_name: "Juggernaut" },
];
const NODE_BY_ID = new Map(NODES.map((node) => [node.id, node]));

/**
 * A life report: unallocated 1 to 3 and 5, allocated 4, an ascendancy node, and the cluster
 * notables 900 (a gain) and 901 (no gain).
 */
const REPORT_RESULT: NodePowerResult = {
  clusters: [
    {
      kind: "notable",
      name: "Fettle",
      node_id: 900,
      power: 35,
      power_text: "35",
      stats: ["+35 to maximum Life"],
    },
    {
      kind: "keystone",
      name: "Cluster Keystone",
      node_id: 901,
      power: 0,
      power_text: "0",
      stats: [],
    },
  ],
  entries: [
    powerEntry(1, 40, { per_point: 10, points: 4 }),
    powerEntry(2, 30, {}),
    powerEntry(3, 20, { per_point: 10, points: null }),
    powerEntry(3, -5, { mastery_effect: null, node_id: 30 }),
    powerEntry(4, -10, { allocated: true, per_point: -15, points: 2 }),
    powerEntry(5, 25, { mastery_effect: 51, points: 2 }),
    powerEntry(6, 99, {}),
  ],
  lower_is_better: false,
  request: { max_depth: null, metric: { kind: "stat", stat: "Life" }, weapon_set: 0 },
};

export { FAR, NODE_BY_ID, REPORT_RESULT, powerEntry };
