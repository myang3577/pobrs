// The demo calculation and its previews share their stat definitions.
/* oxlint-disable eslint/max-lines */

// Demo fixtures mirror the JSON that the Rust commands return, including null and field order.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AllocMode,
  AllocationCounts,
  BuildView,
  ItemDiffPreview,
  NodeDiffPreview,
  StatDelta,
  StatMap,
  TreeGraphView,
  TreeNodeView,
} from "./types";
import { MOCK_GOLD_PER_POINT, allocateNodes, mockProgress, toggleNode } from "./mock-build/passive";
import { demoLabel, partyLife, withSidebar } from "./mock-build/stats";
import { equipCustomItem, extraModBonuses, unequipSlot, updateItemText } from "./mock-build/items";
import { fullDpsTotal, mainSkillName, mockFullDpsSkills } from "./mock-build/skills";
import { jewelRadiusHighlights, syncJewelSockets } from "./mock-build/jewels";
import { compareMockItem } from "./mock-build/items/compare";
import { countAllocation } from "../tree/toolbar/allocation-counts";
import { mockTimelessAnnotations } from "./mock-build/sets/timeless";

import { syncMockGearSockets } from "./mock-build/items/gear-sockets";

const DEMO_ALLOCATED_COUNT = 4;
const DEMO_LEVEL = 90;
const DEMO_ITEM_STR = 10;
const LIFE_PER_NODE = 10;
const LIFE_PER_LEVEL = 12;
const LIFE_RESERVED = 410;

const DIFF_STATS = [
  "TotalDPS",
  "CombinedDPS",
  "FullDPS",
  "BleedDPS",
  "IgniteDPS",
  "PoisonDPS",
  "TotalDotDPS",
  "Life",
  "EnergyShield",
  "Ward",
  "Mana",
  "Spirit",
  "Armour",
  "Evasion",
  "TotalEHP",
  "Str",
  "Dex",
  "Int",
  "FireResist",
  "ColdResist",
  "LightningResist",
  "ChaosResist",
  "MovementSpeedMod",
] as const;

function mainSkillMultiplier(build: BuildView): number {
  const mainGroup = build.skills[build.main_socket_group - 1];
  if (mainGroup === undefined || !mainGroup.enabled) {
    return 0;
  }
  const enabledGems = mainGroup.gems.filter((gem) => gem.enabled).length;
  if (enabledGems === 0) {
    return 0;
  }
  return 0.7 + 0.3 * enabledGems;
}

const BANDIT_BONUS: Readonly<Record<string, { life: number; resist: number; speed: number }>> = {
  Alira: { life: 0, resist: 15, speed: 0 },
  Kraityn: { life: 0, resist: 0, speed: 0.08 },
  Oak: { life: 40, resist: 0, speed: 0 },
};

function banditBonuses(bandit: string | null): { life: number; resist: number; speed: number } {
  return BANDIT_BONUS[bandit ?? ""] ?? { life: 0, resist: 0, speed: 0 };
}

/** Upstream budgets of a build with the default bandit choice. */
const MOCK_MAX_POINTS = 123;
const MOCK_MAX_ASCENDANCY = 8;
const MOCK_WEAPON_SET_POINTS = 24;

/** Adds the point budgets. `PoE` 2 does not count the smaller weapon set against the budget. */
function mockWeaponSetCounts(build: BuildView): {
  readonly count: number;
  readonly shared: number;
  readonly used: readonly [number, number, number];
} {
  const used: readonly [number, number, number] = [
    build.weapon_set_nodes[0].length,
    build.weapon_set_nodes[1].length,
    build.weapon_set_nodes[2].length,
  ];
  let count = 2;
  if (used[2] > 0 || build.weapon_set_count === 3) {
    count = 3;
  }
  const active = used.slice(0, count);
  const shared = active.reduce((sum, value) => sum + value, 0) - Math.max(...active);
  return { count, shared, used };
}

function withBudgets(
  build: BuildView,
  counts: Pick<AllocationCounts, "ascendancy" | "points" | "total">,
): AllocationCounts {
  const budgets = {
    gold_per_point: MOCK_GOLD_PER_POINT,
    max_ascendancy: MOCK_MAX_ASCENDANCY,
    max_points: MOCK_MAX_POINTS,
  };
  if (build.game === "poe1") {
    const progress = mockProgress(build.game, counts.points);
    return { ...counts, ...budgets, budget_points: counts.points, progress };
  }
  const { count, shared, used } = mockWeaponSetCounts(build);
  const budgetPoints = Math.max(0, counts.points - shared);
  return {
    ...counts,
    ...budgets,
    budget_points: budgetPoints,
    progress: mockProgress(build.game, budgetPoints),
    weapon_sets: { count, max: MOCK_WEAPON_SET_POINTS, used },
  };
}

function computeCounts(build: BuildView, tree?: TreeGraphView): AllocationCounts {
  if (tree === undefined) {
    return build.allocation_counts;
  }
  const allocated = build.allocated_nodes;
  return withBudgets(build, {
    ...countAllocation(tree.nodes, allocated),
    total: new Set(allocated).size,
  });
}

function updatedStrings(build: BuildView): Readonly<Record<string, string>> {
  const resolved = mainSkillName(build);
  if (resolved === undefined) {
    return build.strings;
  }
  return { ...build.strings, MainSkillName: resolved };
}

function spiritStatsOf(game: BuildView["game"], baseStats: StatMap, spirit: number): StatMap {
  if (game !== "poe2") {
    return {};
  }
  return {
    Spirit: (baseStats["Spirit"] ?? 0) + spirit,
    SpiritUnreserved: (baseStats["SpiritUnreserved"] ?? 0) + spirit,
  };
}

/** Life of the allocated nodes and the level above those of the demo build. */
function demoLife(build: BuildView): number {
  return (
    (build.allocated_nodes.length - DEMO_ALLOCATED_COUNT) * LIFE_PER_NODE +
    (build.level - DEMO_LEVEL) * LIFE_PER_LEVEL
  );
}

/** Recalculates demo stats from passive nodes, level, bandit, items, and skills. */
function recalculate(source: BuildView, baseStats: StatMap, tree?: TreeGraphView): BuildView {
  const build = syncMockGearSockets(syncJewelSockets(source, tree));
  const counts = computeCounts(build, tree);
  if (!build.evaluated) {
    return { ...build, allocation_counts: counts };
  }
  const mods = extraModBonuses(build, tree);
  const bandit = banditBonuses(build.bandit);
  const dps = (baseStats["TotalDPS"] ?? 0) * mainSkillMultiplier(build);
  const life =
    (baseStats["Life"] ?? 0) + demoLife(build) + mods.life + bandit.life + partyLife(build);
  const fullDpsSkills = mockFullDpsSkills(build, dps);
  return withSidebar({
    ...build,
    allocation_counts: counts,
    full_dps_skills: fullDpsSkills,
    stats: {
      ...build.stats,
      ...spiritStatsOf(build.game, baseStats, mods.spirit),
      Armour: (baseStats["Armour"] ?? 0) + mods.armour,
      ColdResist: (baseStats["ColdResist"] ?? 0) + bandit.resist + mods.coldResist,
      CombinedDPS: dps + (build.stats["TotalDotDPS"] ?? 0),
      Evasion: (baseStats["Evasion"] ?? 0) + mods.evasion,
      FireResist: (baseStats["FireResist"] ?? 0) + bandit.resist + mods.fireResist,
      FullDPS: fullDpsTotal(fullDpsSkills),
      Life: life,
      LifeUnreserved: life - LIFE_RESERVED,
      LightningResist: (baseStats["LightningResist"] ?? 0) + bandit.resist + mods.lightningResist,
      MovementSpeedMod: (baseStats["MovementSpeedMod"] ?? 1) + bandit.speed,
      Str: (baseStats["Str"] ?? 0) + (mods.str - DEMO_ITEM_STR),
      TotalDPS: dps,
    },
    strings: updatedStrings(build),
    tree_annotations: {
      ...build.tree_annotations,
      jewel_radii: jewelRadiusHighlights(build, tree),
      timeless_nodes: mockTimelessAnnotations(build, tree),
    },
  });
}

function requireMasteryNode(tree: TreeGraphView, nodeId: number): TreeNodeView {
  const node = tree.nodes.find((entry) => entry.id === nodeId);
  if (node === undefined) {
    throw new Error(`passive node ${nodeId} not found in the active tree`);
  }
  if (node.kind !== "mastery") {
    throw new Error(`node ${nodeId} is not a mastery node`);
  }
  return node;
}

function setMasteryEffect(
  build: BuildView,
  change: { readonly nodeId: number; readonly effectId: number | null },
  tree: TreeGraphView,
): BuildView {
  const { nodeId, effectId } = change;
  const node = requireMasteryNode(tree, nodeId);
  if (effectId === null) {
    const rest = Object.fromEntries(
      Object.entries(build.mastery_effects).filter(([key]) => Number(key) !== nodeId),
    );
    return { ...build, mastery_effects: rest };
  }
  if (!node.mastery_effects.some((effect) => effect.id === effectId)) {
    throw new Error(`mastery effect ${effectId} is not offered by node ${nodeId}`);
  }
  if (!build.allocated_nodes.includes(nodeId)) {
    throw new Error(`mastery node ${nodeId} is not allocated`);
  }
  return {
    ...build,
    mastery_effects: { ...build.mastery_effects, [String(nodeId)]: effectId },
  };
}

const DELTA_FORMAT = new Intl.NumberFormat("en-US", {
  maximumFractionDigits: 1,
  signDisplay: "exceptZero",
});

function statDelta(
  stat: string,
  prev: number | null | undefined,
  next: number | null | undefined,
): StatDelta | undefined {
  if (typeof prev !== "number" && typeof next !== "number") {
    return undefined;
  }
  const prevVal = prev ?? 0;
  const nextVal = next ?? 0;
  const delta = nextVal - prevVal;
  if (Math.abs(delta) <= 1e-6) {
    return undefined;
  }
  const text = DELTA_FORMAT.format(delta);
  return {
    after: nextVal,
    before: prevVal,
    delta,
    improved: delta > 0,
    line: `${text} ${demoLabel(stat)}`,
    stat,
  };
}

function deltasBetween(build: BuildView, after: BuildView): readonly StatDelta[] {
  const deltas: StatDelta[] = [];
  for (const stat of DIFF_STATS) {
    const entry = statDelta(stat, build.stats[stat], after.stats[stat]);
    if (entry !== undefined) {
      deltas.push(entry);
    }
  }
  return deltas;
}

function diffBetween(
  build: BuildView,
  after: BuildView,
  change: {
    readonly allocated: boolean;
    readonly nodeId: number;
    readonly removedNodes: readonly number[];
  },
): NodeDiffPreview {
  return {
    allocated: change.allocated,
    deltas: deltasBetween(build, after),
    node_id: change.nodeId,
    removed_nodes: change.removedNodes,
  };
}

/** What a preview needs besides the build: the base stats and tree. */
interface PreviewContext {
  readonly baseStats: StatMap;
  readonly tree: TreeGraphView;
}

interface PassivePreviewContext extends PreviewContext {
  readonly weaponSet: AllocMode;
}

function previewItemDiff(
  build: BuildView,
  target: {
    readonly mode: "equip" | "remove" | "update";
    readonly rawText: string;
    readonly slot: string;
  },
  context: PreviewContext,
): ItemDiffPreview {
  const before = recalculate(build, context.baseStats, context.tree);
  let nextBuild = equipCustomItem(build, target.slot, target.rawText);
  if (target.mode === "update") {
    nextBuild = updateItemText(build, target.slot, target.rawText);
  } else if (target.mode === "remove") {
    nextBuild = unequipSlot(build, target.slot);
  }
  const after = recalculate(nextBuild, context.baseStats, context.tree);
  return { deltas: deltasBetween(before, after), slot: target.slot.trim() };
}

/** The demo stat changes of an item in each slot that it fits. */
function compareItem(
  build: BuildView,
  query: Parameters<typeof compareMockItem>[1],
  context: PreviewContext,
): ReturnType<typeof compareMockItem> {
  return compareMockItem(build, query, (input) => previewItemDiff(build, input, context).deltas);
}

/** The highest change. An item that fits no slot has a null change. */
function bestChange(changes: readonly number[]): number | null {
  if (changes.length === 0) {
    // oxlint-disable-next-line unicorn/no-null -- Rust sends a missing change as null.
    return null;
  }
  return Math.max(...changes);
}

/** The demo ranking of items by the change of a stat in their best slot. */
function rankItems(
  build: BuildView,
  query: {
    readonly slot: string | null;
    readonly stat: string;
    readonly texts: readonly string[];
  },
  context: PreviewContext,
): readonly (number | null)[] {
  return query.texts.map((text) => {
    const changes = compareItem(build, { item: { text }, slot: query.slot }, context).map(
      ({ deltas }) => Number(deltas.find((delta) => delta.stat === query.stat)?.delta ?? 0),
    );
    return bestChange(changes);
  });
}

function previewNodeDiff(
  build: BuildView,
  nodeId: number,
  context: PassivePreviewContext,
): NodeDiffPreview {
  const toggled = toggleNode(build, nodeId, {
    tree: context.tree,
    weaponSet: context.weaponSet,
  });
  const allocated = toggled.allocated_nodes.includes(nodeId);
  let removedNodes: readonly number[] = [];
  if (!allocated) {
    const afterSet = new Set(toggled.allocated_nodes);
    removedNodes = [
      nodeId,
      ...build.allocated_nodes.filter((id) => id !== nodeId && !afterSet.has(id)),
    ];
  }
  return diffBetween(build, recalculate(toggled, context.baseStats, context.tree), {
    allocated,
    nodeId,
    removedNodes,
  });
}

function previewNodesAllocation(
  build: BuildView,
  nodeIds: readonly number[],
  context: PassivePreviewContext,
): NodeDiffPreview {
  const target = nodeIds.at(-1);
  if (target === undefined) {
    throw new Error("node list is empty");
  }
  const next = allocateNodes(build, nodeIds, {
    tree: context.tree,
    weaponSet: context.weaponSet,
  });
  const after = recalculate(next, context.baseStats, context.tree);
  return diffBetween(build, after, { allocated: true, nodeId: target, removedNodes: [] });
}

/** The stat change of a choice on a node. */
function previewChoice(
  build: BuildView,
  next: BuildView,
  context: PreviewContext & { readonly nodeId: number },
): NodeDiffPreview {
  const after = recalculate(next, context.baseStats, context.tree);
  return diffBetween(build, after, { allocated: true, nodeId: context.nodeId, removedNodes: [] });
}

function previewMasteryEffect(
  build: BuildView,
  change: { readonly nodeId: number; readonly effectId: number },
  context: PreviewContext,
): NodeDiffPreview {
  const next = setMasteryEffect(build, change, context.tree);
  return previewChoice(build, next, { ...context, nodeId: change.nodeId });
}

export {
  rankItems,
  compareItem,
  deltasBetween,
  previewChoice,
  previewItemDiff,
  previewMasteryEffect,
  previewNodeDiff,
  previewNodesAllocation,
  recalculate,
  setMasteryEffect,
};
