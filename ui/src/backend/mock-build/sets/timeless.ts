// The mock implements the async IPC contract with fixed seed and node data.
/* oxlint-disable eslint/no-magic-numbers, typescript/require-await, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Small conditional values keep fixture records readable.
/* oxlint-disable eslint/no-ternary, eslint/max-lines */

import type {
  ApplyTimelessSeedRequest,
  BuildView,
  IpcClient,
  TimelessFinderCatalog,
  TimelessMatchedNode,
  TimelessModFilter,
  TimelessSeedMatch,
  TimelessSeedSearchRequest,
  TimelessSeedSearchResult,
  TreeGraphView,
  TreeNodeView,
} from "../../types";
import {
  FIXTURE_ROLLS,
  TIMELESS_JEWELS,
  itemText,
  requireConqueror,
  seedMod,
  validateSeed,
} from "./timeless-jewels";
import { addItem, nextItemId, updateItemById } from "../item-pool";
import type { MockTimelessJewel } from "./timeless-jewels";
import type { TimelessFallbackWeightsRequest } from "../../types/timeless";
import type { TimelessNodeAnnotation } from "../../tree-annotations";
import { jewelRadiusOf } from "../../../tree/draw/jewel-radius";
import { powerPaths } from "../passive/power-paths";
import { setTreeJewel } from "../jewels";

type TimelessMockCommands = Pick<
  IpcClient,
  "applyTimelessSeed" | "findTimelessSeeds" | "timelessFallbackWeights" | "timelessFinderCatalog"
>;

interface FinderContext {
  readonly build: BuildView;
  readonly tree: TreeGraphView;
}

interface MockContext {
  readonly requireBuild: () => BuildView;
  readonly loadedContext: () => FinderContext;
  readonly edit: (change: (build: BuildView) => BuildView) => BuildView;
}

const LARGE_RADIUS = jewelRadiusOf("poe1", "Radius: Large") ?? 1800;
const DEFAULT_MAX_RESULTS = 50;

function requireJewel(id: number): MockTimelessJewel {
  const jewel = TIMELESS_JEWELS.find((entry) => entry.id === id);
  if (jewel === undefined) {
    throw new Error(`timeless jewel type ${id} is not 1 to 11`);
  }
  return jewel;
}

function requireSocket(tree: TreeGraphView, id: number): TreeNodeView {
  const node = tree.nodes.find((entry) => entry.id === id);
  if (node?.kind !== "socket") {
    throw new Error(`node ${id} is not a jewel socket`);
  }
  return node;
}

function nodesInRadius(tree: TreeGraphView, socket: TreeNodeView): readonly TreeNodeView[] {
  return tree.nodes.filter(
    (node) => Math.hypot(node.x - socket.x, node.y - socket.y) <= LARGE_RADIUS,
  );
}

function socketOptions({ build, tree }: FinderContext): TimelessFinderCatalog["sockets"] {
  const allocated = new Set(build.allocated_nodes);
  return tree.nodes
    .filter((node) => node.kind === "socket")
    .map((socket) => {
      const inRadius = nodesInRadius(tree, socket);
      const notables = inRadius.filter((node) => node.kind === "notable");
      const keystone = inRadius.find((node) => node.kind === "keystone");
      const current = build.jewel_sockets.find((entry) => entry.node_id === socket.id);
      const currentJewel = build.jewel_items.find((entry) => entry.id === current?.item_id);
      return {
        allocated: allocated.has(socket.id),
        allocated_notables: notables
          .filter((node) => allocated.has(node.id))
          .toSorted((left, right) => left.name.localeCompare(right.name))
          .map((node) => ({ name: node.name, node_id: node.id })),
        allocated_notables_in_radius: notables.filter((node) => allocated.has(node.id)).length,
        current_jewel: currentJewel?.title.split(" — ")[0] ?? null,
        label: `Jewel Socket ${socket.id}${keystone === undefined ? "" : ` (${keystone.name})`}`,
        node_id: socket.id,
        notables_in_radius: notables.length,
      };
    });
}

function catalog(context: FinderContext, id: number): TimelessFinderCatalog {
  const selected = requireJewel(id);
  return {
    ascendancy_notables: context.tree.nodes
      .filter((node) => node.ascendancy && node.kind === "notable")
      .filter((node) => context.build.allocated_nodes.includes(node.id))
      .map((node) => ({ name: node.name, node_id: node.id })),
    jewel_types: TIMELESS_JEWELS.map(
      ({
        base: _base,
        faction: _faction,
        legacy_conquerors: _legacy,
        seed_text: _seed,
        mods: _mods,
        ...jewel
      }) => jewel,
    ),
    searchable_mods: selected.mods.toSorted((left, right) => left.name.localeCompare(right.name)),
    sockets: socketOptions(context),
  };
}

function candidateNodes(
  tree: TreeGraphView,
  socket: TreeNodeView,
  jewel: MockTimelessJewel,
): readonly TreeNodeView[] {
  return nodesInRadius(tree, socket).filter(
    (node) => node.kind === "notable" || (jewel.id === 1 && node.kind === "normal"),
  );
}

/** Checks the filters. Only a fallback weight can be negative. */
function checkedFilters(
  jewel: MockTimelessJewel,
  filters: readonly TimelessModFilter[],
  fallback: boolean,
): readonly Required<TimelessModFilter>[] {
  const seen = new Set<string>();
  return filters.map(({ min_count, mod_id, second_weight, weight }) => {
    if (
      [weight, second_weight].some((each) => !Number.isFinite(each) || (!fallback && each < 0)) ||
      !Number.isSafeInteger(min_count) ||
      min_count < 0
    ) {
      throw new Error(`invalid weight or minimum count for ${mod_id}`);
    }
    if (!jewel.mods.some((mod) => mod.id === mod_id) || seen.has(mod_id)) {
      throw new Error(`unknown or repeated filter ${mod_id}`);
    }
    seen.add(mod_id);
    return { min_count, mod_id, second_weight, weight };
  });
}

/** The filters, then the fallback filters of the passives that the filters leave out. */
function searchFilters(
  jewel: MockTimelessJewel,
  request: TimelessSeedSearchRequest,
): readonly Required<TimelessModFilter>[] {
  const filters = checkedFilters(jewel, request.filters, false);
  const fallback = checkedFilters(jewel, request.fallback_filters, true).filter(
    (entry) => !filters.some((filter) => filter.mod_id === entry.mod_id),
  );
  if (filters.length + fallback.length === 0) {
    throw new Error("a timeless jewel search needs at least one filter");
  }
  return [...filters, ...fallback];
}

function scoredSeed(
  scan: { readonly jewel: MockTimelessJewel; readonly seed: number },
  nodes: readonly {
    readonly node: TreeNodeView;
    readonly allocated: boolean;
    readonly index: number;
  }[],
  filters: readonly Required<TimelessModFilter>[],
): TimelessSeedMatch | undefined {
  const matches = nodes.flatMap(({ allocated, index, node }): readonly TimelessMatchedNode[] => {
    const mod = seedMod(scan.jewel, scan.seed, index);
    const filter = filters.find((entry) => entry.mod_id === mod?.id);
    if (mod === undefined || filter === undefined) {
      return [];
    }
    return [
      {
        allocated,
        is_replacement: mod.is_replacement,
        mod_id: mod.id,
        mod_name: mod.name,
        node_id: node.id,
        original_name: node.name,
        stat_lines: mod.stat_lines,
        weight: filter.weight,
      },
    ];
  });
  const enough = filters.every(
    ({ mod_id, min_count }) =>
      matches.filter((match) => match.mod_id === mod_id).length >= min_count,
  );
  const totalScore = matches.reduce((total, match) => total + match.weight, 0);
  if (totalScore <= 0 || !enough) {
    return undefined;
  }
  return { matched_count: matches.length, matches, seed: scan.seed, total_score: totalScore };
}

function compareSeeds(left: TimelessSeedMatch, right: TimelessSeedMatch): number {
  return (
    right.total_score - left.total_score ||
    right.matched_count - left.matched_count ||
    left.seed - right.seed
  );
}

/** The unallocated passives within `Node Distance` of the allocated ones. */
function nearNodes(
  context: FinderContext,
  request: TimelessSeedSearchRequest,
): ReadonlySet<number> {
  if (request.node_distance === 0) {
    return new Set();
  }
  const paths = powerPaths({
    allocated: context.build.allocated_nodes,
    set1: [],
    set2: [],
    tree: context.tree,
    weaponSet: 0,
  });
  return new Set(
    [...paths].filter(([, path]) => path.length <= request.node_distance).map(([id]) => id),
  );
}

/** Whether `seed` replaces a protected passive (`protectedNodes`). */
function replacesProtected(
  scan: { readonly jewel: MockTimelessJewel; readonly seed: number },
  nodes: readonly { readonly node: TreeNodeView; readonly index: number }[],
  protectedNodes: ReadonlySet<number>,
): boolean {
  return nodes.some(
    ({ index, node }) =>
      protectedNodes.has(node.id) && seedMod(scan.jewel, scan.seed, index)?.is_replacement === true,
  );
}

function scanSeeds(
  context: FinderContext,
  {
    filters,
    jewel,
    socket,
    request,
  }: {
    readonly filters: readonly Required<TimelessModFilter>[];
    readonly jewel: MockTimelessJewel;
    readonly socket: TreeNodeView;
    readonly request: TimelessSeedSearchRequest;
  },
): TimelessSeedSearchResult {
  const allocated = new Set(context.build.allocated_nodes);
  const near = nearNodes(context, request);
  const nodes = candidateNodes(context.tree, socket, jewel)
    .map((node, index) => ({ allocated: allocated.has(node.id), index, node }))
    .filter((entry) => !request.allocated_only || entry.allocated || near.has(entry.node.id));
  const seeds = [...FIXTURE_ROLLS.keys()].map(
    (offset) => jewel.seed_min + offset * jewel.seed_step,
  );
  const protectedNodes = new Set(request.protected_nodes);
  const matches = seeds.flatMap((seed) => {
    if (replacesProtected({ jewel, seed }, nodes, protectedNodes)) {
      return [];
    }
    const result = scoredSeed({ jewel, seed }, nodes, filters);
    return result === undefined ? [] : [result];
  });
  return {
    jewel_type: jewel.id,
    results: matches.toSorted(compareSeeds).slice(0, DEFAULT_MAX_RESULTS),
    seeds_scanned: seeds.length,
    socket_node_id: socket.id,
    total_matches: matches.length,
  };
}

function search(
  context: FinderContext,
  request: TimelessSeedSearchRequest,
): TimelessSeedSearchResult {
  const jewel = requireJewel(request.jewel_type);
  const socket = requireSocket(context.tree, request.socket_node_id);
  const filters = searchFilters(jewel, request);
  requireConqueror(jewel, request.conqueror);
  if (!jewel.conquerors.some((conqueror) => conqueror.lut_available)) {
    throw new Error(`Lookup table missing for ${jewel.name}`);
  }
  return scanSeeds(context, { filters, jewel, request, socket });
}

/**
 * Each mod whose stat lines name the stat gets a weight. A jewel that rolls its stats weighs one
 * point of each roll, so the mock gives the second stat a weight too.
 */
function fallbackWeights(request: TimelessFallbackWeightsRequest): readonly TimelessModFilter[] {
  const jewel = requireJewel(request.jewel_type);
  const secondWeight = jewel.id === 1 || jewel.id > 6 ? 5 : 0;
  const stat = request.stat.toLowerCase();
  return jewel.mods
    .filter((mod) => mod.stat_lines.some((line) => line.toLowerCase().includes(stat)))
    .map((mod) => ({ min_count: 0, mod_id: mod.id, second_weight: secondWeight, weight: 10 }));
}

function existingJewel(
  build: BuildView,
  jewel: MockTimelessJewel,
  socket: number,
): number | undefined {
  const held = build.jewel_sockets.find((entry) => entry.node_id === socket)?.item_id;
  const existing = build.jewel_items.find((item) => item.id === held);
  if (existing?.title.split(" — ")[0] === jewel.item_name) {
    return existing.id;
  }
  return undefined;
}

function applySeed({ build, tree }: FinderContext, request: ApplyTimelessSeedRequest): BuildView {
  const jewel = requireJewel(request.jewel_type);
  const socket = requireSocket(tree, request.socket_node_id);
  const name = requireConqueror(jewel, request.conqueror);
  const { seed } = request;
  validateSeed(jewel, seed);
  const existing = request.replace_existing ? existingJewel(build, jewel, socket.id) : undefined;
  const raw = itemText(jewel, seed, name);
  const itemId = existing ?? nextItemId(build.all_items);
  const next = existing === undefined ? addItem(build, raw) : updateItemById(build, itemId, raw);
  return build.allocated_nodes.includes(socket.id) ? setTreeJewel(next, socket.id, itemId) : next;
}

function socketAnnotations(
  build: BuildView,
  tree: TreeGraphView,
): readonly TimelessNodeAnnotation[] {
  return build.jewel_sockets.flatMap(({ item_id, node_id }) => {
    const item = build.jewel_items.find((entry) => entry.id === item_id);
    const name = item?.title.split(" — ")[0];
    const jewel = TIMELESS_JEWELS.find((entry) => entry.item_name === name);
    const socket = tree.nodes.find((node) => node.id === node_id);
    if (item === undefined || jewel === undefined || socket === undefined) {
      return [];
    }
    const [prefix] = jewel.seed_text;
    const seedLine = item.raw.split("\n").find((line) => line.startsWith(prefix)) ?? "";
    const seed = Number(seedLine.slice(prefix.length).split(" ", 1)[0]);
    return candidateNodes(tree, socket, jewel).flatMap((node, index) => {
      const mod = seedMod(jewel, seed, index);
      if (mod === undefined) {
        return [];
      }
      return [
        {
          display_name: mod.is_replacement ? mod.name : node.name,
          jewel_name: jewel.item_name,
          node_id: node.id,
          original_name: node.name,
          replaced: mod.is_replacement,
          stats: mod.stat_lines,
        },
      ];
    });
  });
}

function mockTimelessAnnotations(
  build: BuildView,
  tree?: TreeGraphView,
): readonly TimelessNodeAnnotation[] {
  return build.game === "poe1" && tree !== undefined ? socketAnnotations(build, tree) : [];
}

function createTimelessMockCommands(context: MockContext): TimelessMockCommands {
  function loadedPoe1(): FinderContext {
    if (context.requireBuild().game !== "poe1") {
      throw new Error("the timeless jewel finder needs a Path of Exile 1 build");
    }
    return context.loadedContext();
  }
  return {
    applyTimelessSeed: async (request) => {
      const { tree } = loadedPoe1();
      return context.edit((build) => applySeed({ build, tree }, request));
    },
    findTimelessSeeds: async (request) => search(loadedPoe1(), request),
    timelessFallbackWeights: async (request) => {
      loadedPoe1();
      return fallbackWeights(request);
    },
    timelessFinderCatalog: async (id) => catalog(loadedPoe1(), id),
  };
}

export { createTimelessMockCommands, mockTimelessAnnotations };
