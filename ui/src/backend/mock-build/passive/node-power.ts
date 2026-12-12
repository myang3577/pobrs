// The floors of the defence weights read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import type {
  BuildView,
  NodePowerEntry,
  NodePowerRequest,
  NodePowerResult,
  StatMap,
  TreeGraphView,
  TreeNodeView,
} from "../../types";
import { mockClusterPower } from "./cluster-power";
import { powerPaths } from "./power-paths";
import { unallocateNode } from "../../mock-prune";

interface NodePowerContext {
  readonly tree: TreeGraphView;
  /** The stats of the build after a change of its passives. */
  readonly evaluate: (build: BuildView) => StatMap;
}

/** One node, or one effect of a mastery, and its path. */
interface Candidate {
  readonly node: TreeNodeView;
  readonly effect: number | null;
  readonly allocated: boolean;
  /** The whole change of the path power. Empty when no path reaches the node. */
  readonly path: readonly number[];
}

/** A calculation of the mock: the build, its request, and the stats after a change. */
interface Measure {
  readonly build: BuildView;
  readonly request: NodePowerRequest;
  readonly context: NodePowerContext;
}

function stat(stats: StatMap, key: string): number {
  const value = stats[key];
  if (typeof value === "number" && Number.isFinite(value)) {
    return value;
  }
  return 0;
}

function rawValue(stats: StatMap, key: string): number {
  if (key === "FullDPS" && !Object.hasOwn(stats, key)) {
    return stat(stats, "CombinedDPS") + stat(stats, "Minion.CombinedDPS");
  }
  if (key.startsWith("Minion")) {
    return stat(stats, `Minion.${key.slice("Minion".length)}`);
  }
  if (key === "AverageDamage" || key === "TotalDot" || key.includes("DPS")) {
    return stat(stats, key) + stat(stats, `Minion.${key}`);
  }
  return stat(stats, key);
}

/** The power stat `key`, as the desktop backend reads it (`powerStatList.GetFromOutput`). */
function statValue(stats: StatMap, key: string): number {
  if (key.endsWith("TakenHit")) {
    return -rawValue(stats, key);
  }
  return rawValue(stats, key);
}

function damage(stats: StatMap): number {
  return stat(stats, "CombinedDPS") || stat(stats, "TotalDPS");
}

function finiteOrZero(value: number): number {
  if (Number.isFinite(value)) {
    return value;
  }
  return 0;
}

/** A short form of the offence and defence of the desktop backend. */
function offenceDefence(after: StatMap, before: StatMap): readonly [number, number] {
  const offence = (damage(after) - damage(before)) / damage(before);
  const life = (stat(after, "Life") - stat(before, "Life")) / Math.max(3000, stat(before, "Life"));
  return [finiteOrZero(offence), life];
}

const REPORT_KINDS: ReadonlySet<string> = new Set(["normal", "notable", "keystone", "mastery"]);

function isReportNode(node: TreeNodeView): boolean {
  return !node.ascendancy && REPORT_KINDS.has(node.kind);
}

function unallocatedCandidates(
  node: TreeNodeView,
  path: readonly number[],
  build: BuildView,
): readonly Candidate[] {
  if (node.kind === "mastery") {
    const taken = new Set(Object.values(build.mastery_effects));
    return node.mastery_effects
      .filter((effect) => !taken.has(effect.id))
      .map((effect) => ({ allocated: false, effect: effect.id, node, path }));
  }
  if (node.stats.length > 0 && REPORT_KINDS.has(node.kind)) {
    return [{ allocated: false, effect: null, node, path }];
  }
  return [];
}

/** The candidate of an allocated node: its path is the node and the nodes that depend on it. */
function allocatedCandidates(node: TreeNodeView, measure: Measure): readonly Candidate[] {
  const { build, request, context } = measure;
  const effect = build.mastery_effects[String(node.id)] ?? null;
  const measured = node.kind !== "mastery" || effect !== null;
  if (request.metric.kind !== "stat" || !measured || !isReportNode(node)) {
    return [];
  }
  const rest = new Set(unallocateNode(build.allocated_nodes, node.id, context.tree));
  const path = build.allocated_nodes.filter((id) => !rest.has(id));
  return [{ allocated: true, effect, node, path }];
}

function isTooDeep(path: readonly number[], maxDepth: number | null): boolean {
  return maxDepth !== null && (path.length === 0 || path.length > maxDepth);
}

/** The nodes and mastery effects that the request measures. */
function candidates(measure: Measure): readonly Candidate[] {
  const { build, request, context } = measure;
  const paths = powerPaths({
    allocated: build.allocated_nodes,
    set1: build.weapon_set1_nodes,
    set2: build.weapon_set2_nodes,
    tree: context.tree,
    weaponSet: request.weapon_set,
  });
  const allocated = new Set(build.allocated_nodes);
  return context.tree.nodes.flatMap((node): readonly Candidate[] => {
    if (allocated.has(node.id)) {
      return allocatedCandidates(node, measure);
    }
    const path = paths.get(node.id) ?? [];
    if (isTooDeep(path, request.max_depth)) {
      return [];
    }
    return unallocatedCandidates(node, path, build);
  });
}

/** The build after allocating or removing `nodes` of `candidate`. */
function changed(build: BuildView, candidate: Candidate, nodes: readonly number[]): BuildView {
  if (candidate.allocated) {
    return {
      ...build,
      allocated_nodes: build.allocated_nodes.filter((id) => !nodes.includes(id)),
    };
  }
  const added = nodes.filter((id) => !build.allocated_nodes.includes(id));
  const masteries = { ...build.mastery_effects };
  if (candidate.effect !== null) {
    masteries[String(candidate.node.id)] = candidate.effect;
  }
  return {
    ...build,
    allocated_nodes: [...build.allocated_nodes, ...added],
    mastery_effects: masteries,
  };
}

function pathPoints(candidate: Candidate): number | null {
  if (candidate.path.length === 0) {
    return null;
  }
  return candidate.path.length;
}

/** The change of the whole path per point. A node without a path has none. */
function perPoint(candidate: Candidate, measure: Measure, key: string): number {
  const points = pathPoints(candidate);
  if (points === null) {
    return 0;
  }
  const { build, context } = measure;
  const whole = context.evaluate(changed(build, candidate, candidate.path));
  return (statValue(whole, key) - statValue(build.stats, key)) / points;
}

function entry(candidate: Candidate, measure: Measure): NodePowerEntry {
  const { build, request, context } = measure;
  const single = context.evaluate(changed(build, candidate, [candidate.node.id]));
  const base = {
    allocated: candidate.allocated,
    mastery_effect: candidate.effect,
    node_id: candidate.node.id,
    points: pathPoints(candidate),
  };
  if (request.metric.kind === "offence_defence") {
    const [power, defence] = offenceDefence(single, build.stats);
    return { ...base, defence, per_point: 0, per_point_text: "", power, power_text: "" };
  }
  const key = request.metric.stat;
  const power = statValue(single, key) - statValue(build.stats, key);
  const pathPower = perPoint(candidate, measure, key);
  return {
    ...base,
    defence: null,
    per_point: pathPower,
    per_point_text: pathPower.toFixed(1),
    power,
    power_text: power.toFixed(1),
  };
}

function byNodeAndEffect(left: NodePowerEntry, right: NodePowerEntry): number {
  return left.node_id - right.node_id || (left.mastery_effect ?? 0) - (right.mastery_effect ?? 0);
}

/** The mock node power: each node alone, and its whole path per point, like the desktop backend. */
function mockNodePower(
  build: BuildView,
  request: NodePowerRequest,
  context: NodePowerContext,
): NodePowerResult {
  // Like the desktop backend, an invalid weapon set fails even without candidates.
  if (request.weapon_set > 0 && build.game !== "poe2") {
    throw new Error("weapon set passive allocation is only supported for PoE 2");
  }
  const measure = { build, context, request };
  const entries = candidates(measure)
    .map((candidate) => entry(candidate, measure))
    .filter((each) => Number.isFinite(each.power))
    .toSorted(byNodeAndEffect);
  const clusters = mockClusterPower({
    build,
    evaluate: context.evaluate,
    metric: request.metric,
    value: statValue,
  });
  return { clusters, entries, lower_is_better: false, request };
}

export { mockNodePower };
