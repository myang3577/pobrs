// Demo fixtures mirror the JSON that the Rust commands return, including null and field order.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AllocationCounts,
  BuildView,
  NodeDiffPreview,
  StatDelta,
  StatMap,
  TreeGraphView,
  TreeNodeView,
} from "./types";
import { countAllocation } from "../tree/toolbar/allocation-counts";
import { unallocateNode } from "./mock-prune";

const DEMO_ALLOCATED_COUNT = 4;
const DEMO_LEVEL = 90;
const DEMO_ITEM_STR = 10;
const LIFE_PER_NODE = 10;
const LIFE_PER_LEVEL = 12;
const LIFE_RESERVED = 410;

const DIFF_STATS = [
  "TotalDPS",
  "CombinedDPS",
  "Life",
  "EnergyShield",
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

function masteryModLines(build: BuildView, tree?: TreeGraphView): string[] {
  if (tree === undefined) {
    return [];
  }
  const allocated = new Set(build.allocated_nodes);
  const byId = new Map(tree.nodes.map((node) => [node.id, node]));
  return Object.entries(build.mastery_effects).flatMap(([nodeIdText, effectId]) => {
    const nodeId = Number(nodeIdText);
    if (!allocated.has(nodeId)) {
      return [];
    }
    const effect = byId.get(nodeId)?.mastery_effects.find((entry) => entry.id === effectId);
    return effect?.stats ?? [];
  });
}

/** Modifier lines of the equipped items, active mastery effects, and `customMods`. */
function modLines(build: BuildView, tree?: TreeGraphView): string[] {
  const custom = build.config.find((input) => input.name === "customMods")?.value ?? "";
  const masteryLines = masteryModLines(build, tree);
  return [...build.items.map((item) => item.raw), custom, ...masteryLines].flatMap((text) =>
    text.split("\n"),
  );
}

function sumModStat(build: BuildView, pattern: RegExp, tree?: TreeGraphView): number {
  let total = 0;
  for (const line of modLines(build, tree)) {
    const amount = pattern.exec(line.trim())?.groups?.["amount"];
    if (amount !== undefined) {
      total += Number(amount);
    }
  }
  return total;
}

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

function banditBonuses(bandit: string | null): { life: number; resist: number; speed: number } {
  if (bandit === "Oak") {
    return { life: 40, resist: 0, speed: 0 };
  }
  if (bandit === "Alira") {
    return { life: 0, resist: 15, speed: 0 };
  }
  if (bandit === "Kraityn") {
    return { life: 0, resist: 0, speed: 0.08 };
  }
  return { life: 0, resist: 0, speed: 0 };
}

function fullDpsBonus(build: BuildView): number {
  let bonus = 0;
  for (const group of build.skills) {
    if (group.enabled && group.include_in_full_dps) {
      bonus += group.gems.filter((gem) => gem.enabled).length * 25_000;
    }
  }
  return bonus;
}

function computeCounts(
  allocated: readonly number[],
  fallback: AllocationCounts,
  tree?: TreeGraphView,
): AllocationCounts {
  if (tree === undefined) {
    return fallback;
  }
  return { ...countAllocation(tree.nodes, allocated), total: new Set(allocated).size };
}

/** Recalculates demo stats from passive nodes, level, bandit, items, and skills. */
function recalculate(build: BuildView, baseStats: StatMap, tree?: TreeGraphView): BuildView {
  const counts = computeCounts(build.allocated_nodes, build.allocation_counts, tree);
  if (!build.evaluated) {
    return { ...build, allocation_counts: counts };
  }
  const extraLife =
    (build.allocated_nodes.length - DEMO_ALLOCATED_COUNT) * LIFE_PER_NODE +
    (build.level - DEMO_LEVEL) * LIFE_PER_LEVEL +
    sumModStat(build, /^\+(?<amount>\d+)\s+to maximum Life/u, tree);
  const itemStrDelta = sumModStat(build, /^\+(?<amount>\d+)\s+to Strength/u, tree) - DEMO_ITEM_STR;
  const bandit = banditBonuses(build.bandit);
  const dps = (baseStats["TotalDPS"] ?? 0) * mainSkillMultiplier(build);
  const life = (baseStats["Life"] ?? 0) + extraLife + bandit.life;

  return {
    ...build,
    allocation_counts: counts,
    stats: {
      ...build.stats,
      ColdResist: (baseStats["ColdResist"] ?? 0) + bandit.resist,
      CombinedDPS: dps + fullDpsBonus(build),
      FireResist: (baseStats["FireResist"] ?? 0) + bandit.resist,
      FullDPS: dps + fullDpsBonus(build),
      Life: life,
      LifeUnreserved: life - LIFE_RESERVED,
      LightningResist: (baseStats["LightningResist"] ?? 0) + bandit.resist,
      MovementSpeedMod: (baseStats["MovementSpeedMod"] ?? 1) + bandit.speed,
      Str: (baseStats["Str"] ?? 0) + itemStrDelta,
      TotalDPS: dps,
    },
  };
}

function nextAllocatedNodes(
  current: readonly number[],
  nodeId: number,
  tree: TreeGraphView,
): readonly number[] {
  if (current.includes(nodeId)) {
    return unallocateNode(current, nodeId, tree);
  }
  return [...current, nodeId];
}

function toggleNode(build: BuildView, nodeId: number, tree: TreeGraphView): BuildView {
  const allocated_nodes = nextAllocatedNodes(build.allocated_nodes, nodeId, tree);
  const allocatedSet = new Set(allocated_nodes);
  const mastery_effects = Object.fromEntries(
    Object.entries(build.mastery_effects).filter(([key]) => allocatedSet.has(Number(key))),
  );
  return { ...build, allocated_nodes, mastery_effects };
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
  return { after: nextVal, before: prevVal, delta, stat };
}

function allocateNodes(build: BuildView, nodeIds: readonly number[]): BuildView {
  const added = nodeIds.filter(
    (id, index) => !build.allocated_nodes.includes(id) && nodeIds.indexOf(id) === index,
  );
  return { ...build, allocated_nodes: [...build.allocated_nodes, ...added] };
}

function diffBetween(
  build: BuildView,
  after: BuildView,
  change: { readonly allocated: boolean; readonly nodeId: number },
): NodeDiffPreview {
  const deltas: StatDelta[] = [];
  for (const stat of DIFF_STATS) {
    const entry = statDelta(stat, build.stats[stat], after.stats[stat]);
    if (entry !== undefined) {
      deltas.push(entry);
    }
  }
  return { allocated: change.allocated, deltas, node_id: change.nodeId };
}

/** What a preview needs besides the build: the base stats and the tree of the game. */
interface PreviewContext {
  readonly baseStats: StatMap;
  readonly tree: TreeGraphView;
}

function previewNodeDiff(
  build: BuildView,
  nodeId: number,
  context: PreviewContext,
): NodeDiffPreview {
  const toggled = toggleNode(build, nodeId, context.tree);
  const allocated = toggled.allocated_nodes.includes(nodeId);
  return diffBetween(build, recalculate(toggled, context.baseStats, context.tree), {
    allocated,
    nodeId,
  });
}

function previewNodesAllocation(
  build: BuildView,
  nodeIds: readonly number[],
  baseStats: StatMap,
): NodeDiffPreview {
  const target = nodeIds.at(-1);
  if (target === undefined) {
    throw new Error("node list is empty");
  }
  const after = recalculate(allocateNodes(build, nodeIds), baseStats);
  return diffBetween(build, after, { allocated: true, nodeId: target });
}

export {
  allocateNodes,
  previewNodeDiff,
  previewNodesAllocation,
  recalculate,
  setMasteryEffect,
  toggleNode,
};
