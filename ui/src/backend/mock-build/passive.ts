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
} from "../types";
import { powerCandidatePaths } from "../../tree/path/power-candidates";
import { unallocateNodeWithSets } from "../mock-prune";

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
      weapon_set1_nodes: build.weapon_set1_nodes.filter((id) => allocatedSet.has(id)),
      weapon_set2_nodes: build.weapon_set2_nodes.filter((id) => allocatedSet.has(id)),
    };
  }
  const allocated_nodes = [...build.allocated_nodes, nodeId];
  const sets = applyWeaponSetOnAdd(build, {
    added: [nodeId],
    allIds: [nodeId],
    tree: context.tree,
    weaponSet,
  });
  return { ...build, allocated_nodes, ...sets };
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
  return { ...build, allocated_nodes: [...build.allocated_nodes, ...added], ...sets };
}

/**
 * The calculation output keys of each power stat, as in the desktop backend. The first finite
 * key wins: combined DPS falls back to total DPS.
 */
const POWER_STAT_KEYS: Readonly<Record<PowerStat, readonly string[]>> = {
  combined_dps: ["CombinedDPS", "TotalDPS"],
  dps: ["TotalDPS"],
  ehp: ["TotalEHP"],
  es: ["EnergyShield"],
  full_dps: ["FullDPS"],
  life: ["Life"],
};

interface NodePowerContext {
  readonly tree: TreeGraphView;
  readonly weaponSet: AllocMode;
  /** The stats after allocating a path on a copy of the build. */
  readonly evaluate: (path: readonly number[]) => StatMap;
}

/** The first finite stat of `keys`, or `undefined` when none is finite. */
function finiteStat(stats: StatMap, keys: readonly string[]): number | undefined {
  for (const key of keys) {
    const value = stats[key];
    if (typeof value === "number" && Number.isFinite(value)) {
      return value;
    }
  }
  return undefined;
}

/** The stat change of allocating `path`. It is empty when the stat is not finite after it. */
function powerEntry(
  context: NodePowerContext,
  baseline: { readonly before: number; readonly keys: readonly string[] },
  path: readonly number[],
): NodePowerEntry[] {
  const after = finiteStat(context.evaluate(path), baseline.keys);
  const nodeId = path.at(-1);
  if (after === undefined || nodeId === undefined) {
    return [];
  }
  return [{ delta: after - baseline.before, node_id: nodeId, points: path.length }];
}

/** Entries sorted by node ID. Without a finite baseline stat there are none. */
function powerEntries(
  build: BuildView,
  baseline: { readonly before: number | undefined; readonly keys: readonly string[] },
  context: NodePowerContext,
): readonly NodePowerEntry[] {
  const { before, keys } = baseline;
  if (before === undefined) {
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
    .flatMap((path) => powerEntry(context, { before, keys }, path))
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
  const keys = POWER_STAT_KEYS[stat];
  const before = finiteStat(build.stats, keys);
  const entries = powerEntries(build, { before, keys }, context);
  const max_abs_delta = Math.max(0, ...entries.map((entry) => Math.abs(entry.delta)));
  return { baseline_value: before ?? 0, entries, max_abs_delta, stat };
}

export { allocateNodes, mockNodePower, toggleNode };
