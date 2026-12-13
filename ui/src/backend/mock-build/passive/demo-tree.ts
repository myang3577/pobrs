// Short ternaries keep the node list flat.
/* oxlint-disable eslint/no-ternary */

// Fixtures mirror the JSON that the Rust commands return. Geometry values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type {
  Game,
  MasteryEffectView,
  TreeGraphView,
  TreeNodeKind,
  TreeNodeView,
} from "../../types";

const TREE_VERSIONS: Readonly<Record<Game, string>> = { poe1: "3_30", poe2: "1_0" };

const DEMO_FIXED_JEWEL_RADII: Readonly<Record<Game, Readonly<Record<string, number>>>> = {
  poe1: { Large: 1800, Massive: 2880, Medium: 1440, Small: 960, "Very Large": 2400 },
  poe2: { Large: 1092, Medium: 966, Small: 840, "Very Large": 1260 },
};

const TREE_KINDS: readonly TreeNodeKind[] = [
  "start",
  "normal",
  "normal",
  "notable",
  "normal",
  "keystone",
  "normal",
  "socket",
  "mastery",
];

/** The `PoE` 2 demo node whose attribute the user chooses. */
const DEMO_ATTRIBUTE_NODE = 7;

/** The attribute options of the `PoE` 2 demo tree. The last ones need the demo ascendancy node. */
const DEMO_ATTRIBUTE_OPTIONS: NonNullable<TreeGraphView["attribute_options"]> = [
  { attribute: "strength", unlocked_by: [] },
  { attribute: "dexterity", unlocked_by: [] },
  { attribute: "intelligence", unlocked_by: [] },
  { attribute: "damage", unlocked_by: [9] },
  { attribute: "defences", unlocked_by: [9] },
  { attribute: "cost_efficiency", unlocked_by: [9] },
];

const DEMO_MASTERY_EFFECTS: readonly MasteryEffectView[] = [
  { id: 901, stats: ["+50 to maximum Life"], unsupported_lines: [] },
  { id: 902, stats: ["+30 to Strength"], unsupported_lines: [] },
];

const DEMO_ASCENDANCIES: NonNullable<TreeGraphView["ascendancies"]> = [
  { class_name: "Marauder", kind: "class", name: "Juggernaut", node_name: "Juggernaut" },
  { class_name: "Marauder", kind: "class", name: "Berserker", node_name: "Berserker" },
  { class_name: "Witch", kind: "class", name: "Occultist", node_name: "Occultist" },
  { id: 5, kind: "bloodline", legacy: false, name: "Oshabi Bloodline", node_name: "Oshabi" },
  { id: 1, kind: "bloodline", legacy: true, name: "Warden of the Maji", node_name: "Warden" },
];

/** The tattoos of the `PoE` 1 demo tree: those of keystones, then the runegrafts. */
const DEMO_TATTOO_GROUPS: NonNullable<TreeGraphView["tattoo_groups"]> = [
  [
    { legacy: false, name: "Acrobatics", stats: ["+30 to maximum Life"] },
    { legacy: false, name: "Blood Magic", stats: ["+60 to maximum Life"] },
    { legacy: true, name: "Old Keystone", stats: ["+90 to maximum Life"] },
  ],
  [{ legacy: false, name: "Runegraft of the Fortress", stats: ["+25 to Strength"] }],
];

const KEYSTONE_GROUP = 0;
const MASTERY_GROUP = 1;

function demoTattooChoice(game: Game, kind: TreeNodeKind): TreeNodeView["choice"] {
  if (game === "poe1" && kind === "keystone") {
    return { group: KEYSTONE_GROUP, kind: "tattoo" };
  }
  if (game === "poe1" && kind === "mastery") {
    return { group: MASTERY_GROUP, kind: "tattoo" };
  }
  return undefined;
}

/** A small ring of nodes. The real tree has thousands. */
function demoTree(game: Game): TreeGraphView {
  const nodes = TREE_KINDS.map((kind, index): TreeNodeView => {
    const angle = (index / TREE_KINDS.length) * Math.PI * 2;
    const attribute = game === "poe2" && index + 1 === DEMO_ATTRIBUTE_NODE;
    return {
      // The last node stands in for an ascendancy node.
      ascendancy: index === TREE_KINDS.length - 1,
      ascendancy_name: index === TREE_KINDS.length - 1 ? "Juggernaut" : null,
      choice: attribute ? { kind: "attribute" } : demoTattooChoice(game, kind),
      granted_skills: [],
      id: index + 1,
      kind,
      mastery_effects: game === "poe1" && kind === "mastery" ? DEMO_MASTERY_EFFECTS : [],
      name: attribute ? "Attribute" : `${kind} ${index + 1}`,
      stats: [attribute ? "+5 to any Attribute" : `${kind} stat line`],
      unsupported_lines: [],
      x: Math.round(Math.cos(angle) * 400),
      y: Math.round(Math.sin(angle) * 400),
    };
  });
  const edges = nodes.map((node, index): readonly [number, number] => [
    node.id,
    nodes[(index + 1) % nodes.length]?.id ?? node.id,
  ]);
  // The ring is one orbit around the origin. The ascendancy node joins by straight lines.
  const ringNodes = new Set(nodes.filter((node) => !node.ascendancy).map((node) => node.id));
  const arcs = edges
    .filter(([from, to]) => ringNodes.has(from) && ringNodes.has(to))
    .map(([from, to]) => ({
      from: Math.min(from, to),
      radius: 400,
      to: Math.max(from, to),
      x: 0,
      y: 0,
    }));
  return {
    arcs,
    edges,
    fixed_jewel_radii: DEMO_FIXED_JEWEL_RADII[game],
    nodes,
    ...(game === "poe1" && {
      ascendancies: DEMO_ASCENDANCIES,
      tattoo_groups: DEMO_TATTOO_GROUPS,
    }),
    ...(game === "poe2" && { attribute_options: DEMO_ATTRIBUTE_OPTIONS }),
    version: TREE_VERSIONS[game],
  };
}

export { TREE_VERSIONS, demoTree };
