// Weapon sets are numbered 0, 1, and 2, as in the build file.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AllocMode,
  BuildView,
  NodePowerEntry,
  NodePowerResult,
  PowerStat,
  StatMap,
  TreeGraphView,
} from "../../types";
import { withAttributes, withoutUnallocatedAttributes } from "./choices";
import { powerCandidatePaths } from "../../../tree/path/power-candidates";
import { unallocateNodeWithSets } from "../../mock-prune";

interface PassiveEditContext {
  readonly tree?: TreeGraphView | undefined;
  readonly weaponSet: AllocMode;
}

function validateWeaponSet(game: BuildView["game"], weaponSet: AllocMode): void {
  if (weaponSet > 0 && game !== "poe2") {
    throw new Error("weapon set passive allocation is only supported for PoE 2");
  }
}

function staysMain(tree: TreeGraphView | undefined, nodeId: number): boolean {
  const node = tree?.nodes.find((entry) => entry.id === nodeId);
  return (
    node !== undefined &&
    (node.ascendancy || node.kind === "keystone" || node.kind === "socket" || node.kind === "start")
  );
}

interface WeaponSetAssignInput {
  readonly added: readonly number[];
  readonly allIds: readonly number[];
  readonly weaponSet: AllocMode;
  readonly tree?: TreeGraphView | undefined;
}

function applyWeaponSetOnAdd(
  build: BuildView,
  input: WeaponSetAssignInput,
): Pick<BuildView, "weapon_set1_nodes" | "weapon_set2_nodes"> {
  if (input.weaponSet === 0) {
    const promoted = new Set(input.allIds);
    return {
      weapon_set1_nodes: build.weapon_set1_nodes.filter((id) => !promoted.has(id)),
      weapon_set2_nodes: build.weapon_set2_nodes.filter((id) => !promoted.has(id)),
    };
  }
  const eligible = input.added.filter((id) => !staysMain(input.tree, id));
  const eligibleSet = new Set(eligible);
  const set1 = build.weapon_set1_nodes.filter((id) => !eligibleSet.has(id));
  const set2 = build.weapon_set2_nodes.filter((id) => !eligibleSet.has(id));
  if (input.weaponSet === 1) {
    return { weapon_set1_nodes: [...set1, ...eligible], weapon_set2_nodes: set2 };
  }
  return { weapon_set1_nodes: set1, weapon_set2_nodes: [...set2, ...eligible] };
}

/** Allocates a list of passive nodes in the mock build under `weaponSet`. */
function allocateNodes(
  build: BuildView,
  nodeIds: readonly number[],
  context: PassiveEditContext,
): BuildView {
  const { weaponSet } = context;
  validateWeaponSet(build.game, weaponSet);
  const added = nodeIds.filter(
    (id, index) => !build.allocated_nodes.includes(id) && nodeIds.indexOf(id) === index,
  );
  const sets = applyWeaponSetOnAdd(build, {
    added,
    allIds: nodeIds,
    tree: context.tree,
    weaponSet,
  });
  const node_overrides = withAttributes(build, added, {
    attribute: build.path_attribute,
    tree: context.tree,
  });
  return {
    ...build,
    allocated_nodes: [...build.allocated_nodes, ...added],
    node_overrides,
    ...sets,
  };
}

/** Toggles one passive node in the mock build, applying weapon-set rules and pruning. */
function toggleNode(
  build: BuildView,
  nodeId: number,
  context: { readonly tree: TreeGraphView; readonly weaponSet: AllocMode },
): BuildView {
  const { weaponSet } = context;
  validateWeaponSet(build.game, weaponSet);
  if (build.allocated_nodes.includes(nodeId)) {
    const allocated_nodes = unallocateNodeWithSets(build.allocated_nodes, nodeId, {
      sets: { set1: build.weapon_set1_nodes, set2: build.weapon_set2_nodes },
      tree: context.tree,
    });
    const allocatedSet = new Set(allocated_nodes);
    const mastery_effects = Object.fromEntries(
      Object.entries(build.mastery_effects).filter(([key]) => allocatedSet.has(Number(key))),
    );
    return {
      ...build,
      allocated_nodes,
      mastery_effects,
      node_overrides: withoutUnallocatedAttributes(build, allocated_nodes, context.tree),
      weapon_set1_nodes: build.weapon_set1_nodes.filter((id) => allocatedSet.has(id)),
      weapon_set2_nodes: build.weapon_set2_nodes.filter((id) => allocatedSet.has(id)),
    };
  }
  return allocateNodes(build, [nodeId], context);
}

/**
 * The calculation output keys of each power stat, as in the desktop backend. The first present
 * key of the baseline wins, and candidates read only that key: combined DPS falls back to total
 * DPS.
 */
const POWER_STAT_KEYS: Readonly<Record<PowerStat, readonly string[]>> = {
  chaos_max_hit: ["ChaosMaximumHitTaken"],
  cold_max_hit: ["ColdMaximumHitTaken"],
  combined_dps: ["CombinedDPS", "TotalDPS"],
  dps: ["TotalDPS"],
  ehp: ["TotalEHP"],
  es: ["EnergyShield"],
  fire_max_hit: ["FireMaximumHitTaken"],
  full_dps: ["FullDPS"],
  life: ["Life"],
  lightning_max_hit: ["LightningMaximumHitTaken"],
  physical_max_hit: ["PhysicalMaximumHitTaken"],
};

interface NodePowerContext {
  readonly tree: TreeGraphView;
  readonly weaponSet: AllocMode;
  /** The stats after allocating a path on a copy of the build. */
  readonly evaluate: (path: readonly number[]) => StatMap;
}

/** The baseline output key and its finite value. */
interface ResolvedStat {
  readonly key: string;
  readonly before: number;
}

/** Normalizes `-0` to `+0`, like the desktop backend. */
function normalizeZero(value: number): number {
  // `-0 + 0` is `+0`; every other value stays the same.
  return value + 0;
}

/** The finite value of `key`, or `undefined`. */
function finiteStat(stats: StatMap, key: string): number | undefined {
  const value = stats[key];
  if (typeof value === "number" && Number.isFinite(value)) {
    return value;
  }
  return undefined;
}

/** The first present key of `keys` and its value, or `undefined` when missing or not finite. */
function resolveStat(stats: StatMap, keys: readonly string[]): ResolvedStat | undefined {
  const key = keys.find((each) => Object.hasOwn(stats, each));
  if (key === undefined) {
    return undefined;
  }
  const before = finiteStat(stats, key);
  if (before === undefined) {
    return undefined;
  }
  return { before: normalizeZero(before), key };
}

/** The stat change of allocating `path`. It is empty when the stat is not finite after it. */
function powerEntry(
  context: NodePowerContext,
  baseline: ResolvedStat,
  path: readonly number[],
): NodePowerEntry[] {
  const after = finiteStat(context.evaluate(path), baseline.key);
  const nodeId = path.at(-1);
  if (after === undefined || nodeId === undefined) {
    return [];
  }
  const delta = normalizeZero(after - baseline.before);
  if (!Number.isFinite(delta)) {
    return [];
  }
  return [{ delta, node_id: nodeId, points: path.length }];
}

/** Entries sorted by node ID. Without a finite baseline stat there are none. */
function powerEntries(
  build: BuildView,
  baseline: ResolvedStat | undefined,
  context: NodePowerContext,
): readonly NodePowerEntry[] {
  if (baseline === undefined) {
    return [];
  }
  const request = {
    allocated: build.allocated_nodes,
    set1: build.weapon_set1_nodes,
    set2: build.weapon_set2_nodes,
    tree: context.tree,
    weaponSet: context.weaponSet,
  };
  return powerCandidatePaths(request)
    .flatMap((path) => powerEntry(context, baseline, path))
    .toSorted((left, right) => left.node_id - right.node_id);
}

/** The mock heatmap: the stat change of each candidate path, like the desktop backend. */
function mockNodePower(
  build: BuildView,
  stat: PowerStat,
  context: NodePowerContext,
): NodePowerResult {
  // Like the desktop backend, an invalid weapon set fails even without candidates.
  validateWeaponSet(build.game, context.weaponSet);
  const baseline = resolveStat(build.stats, POWER_STAT_KEYS[stat]);
  const entries = powerEntries(build, baseline, context);
  const max_abs_delta = Math.max(0, ...entries.map((entry) => Math.abs(entry.delta)));
  return { baseline_value: baseline?.before ?? 0, entries, max_abs_delta, stat };
}

/** Keeps the class start nodes and unallocates the rest, like upstream `PassiveSpec:ResetNodes`. */
function resetTree(build: BuildView, tree: TreeGraphView): BuildView {
  const starts = new Set(tree.nodes.filter((node) => node.kind === "start").map((node) => node.id));
  const allocated_nodes = build.allocated_nodes.filter((id) => starts.has(id));
  return {
    ...build,
    allocated_nodes,
    mastery_effects: {},
    node_overrides: withoutUnallocatedAttributes(build, allocated_nodes, tree),
    weapon_set1_nodes: [],
    weapon_set2_nodes: [],
  };
}

export { POWER_STAT_KEYS, allocateNodes, mockNodePower, resetTree, resolveStat, toggleNode };
export { MOCK_GOLD_PER_POINT, mockProgress } from "./progress";
export { TREE_VERSIONS } from "./demo-tree";
