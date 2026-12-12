// Mock fixtures mirror Rust Option<T> null payloads and deterministic stat deltas.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types, typescript/require-await */

import type {
  AnointRankEntry,
  AnointRankResult,
  BuildView,
  Game,
  IpcClient,
  PowerStat,
  RankAnointsInput,
  TreeGraphView,
} from "../../types";
import { POWER_STAT_KEYS, resetTree, resolveStat } from "./index";
import { copySetSnapshots, createSet, mockCompareTreeSpecs } from "../sets";

interface MockAnointCandidate {
  readonly node_id: number;
  readonly name: string;
  readonly stats: readonly string[];
  readonly recipe: readonly string[];
  /** Changes by stat. A missing stat does not change. */
  readonly deltas: Partial<Readonly<Record<PowerStat, number>>>;
}

const MOCK_ANOINTS: Readonly<Record<Game, readonly MockAnointCandidate[]>> = {
  poe1: [
    {
      deltas: { combined_dps: 14_200, dps: 14_200, ehp: 400, es: 0, full_dps: 14_200, life: 0 },
      name: "Savagery",
      node_id: 101,
      recipe: ["CrimsonOil", "BlackOil", "VioletOil"],
      stats: ["+1 to Maximum Frenzy Charges", "10% increased Attack Speed"],
    },
    {
      deltas: { combined_dps: 2800, dps: 2800, ehp: 3400, es: 0, full_dps: 2800, life: 420 },
      name: "Discipline and Training",
      node_id: 102,
      recipe: ["ClearOil", "TealOil", "CrimsonOil"],
      stats: ["+30 to maximum Life", "10% increased maximum Life"],
    },
    {
      deltas: { combined_dps: 6100, dps: 6100, ehp: 1500, es: 145, full_dps: 6100, life: 90 },
      name: "Charisma",
      node_id: 103,
      recipe: ["OpalescentOil", "GoldenOil", "GoldenOil"],
      stats: ["16% increased Mana Reservation Efficiency of Skills"],
    },
    {
      deltas: { combined_dps: 1950, dps: 1950, ehp: 900, es: 0, full_dps: 1950, life: 15 },
      name: "Beef",
      node_id: 104,
      recipe: ["AmberOil", "AmberOil", "VerdantOil"],
      stats: ["+30 to Strength"],
    },
  ],
  poe2: [
    {
      deltas: { combined_dps: 11_800, dps: 11_800, ehp: 550, es: 0, full_dps: 11_800, life: 0 },
      name: "High Alert",
      node_id: 201,
      recipe: ["Paranoia", "Greed", "Envy"],
      stats: ["25% increased Evasion Rating", "10% increased Attack Speed"],
    },
    {
      deltas: { combined_dps: 3200, dps: 3200, ehp: 2900, es: 0, full_dps: 3200, life: 360 },
      name: "Robust",
      node_id: 202,
      recipe: ["Isolation", "Suffering", "Fear"],
      stats: ["+30 to maximum Life", "15% increased Life Regeneration rate"],
    },
    {
      deltas: { combined_dps: 7400, dps: 7400, ehp: 800, es: 160, full_dps: 7400, life: 0 },
      name: "Pure Power",
      node_id: 203,
      recipe: ["Despair", "Guilt", "Ire"],
      stats: ["2% increased Lightning Damage per 10 Intelligence"],
    },
  ],
};

function matchesAnointQuery(candidate: MockAnointCandidate, needle: string): boolean {
  if (needle === "") {
    return true;
  }
  return (
    candidate.name.toLowerCase().includes(needle) ||
    candidate.stats.some((stat) => stat.toLowerCase().includes(needle)) ||
    candidate.recipe.some((oil) => oil.toLowerCase().includes(needle))
  );
}

function relativeDeltaOf(delta: number, baseline: number): number | null {
  if (baseline <= 0) {
    return null;
  }
  return delta / baseline + 0;
}

/** Deterministic mock anoint ranking mirroring `AppState::rank_anoints`. */
function mockRankAnoints(build: BuildView, input: RankAnointsInput): AnointRankResult {
  const current_anoint =
    build.items.find((item) => item.slot === "Amulet")?.craft_state.anoints[input.anoint] ?? null;
  const baseline = resolveStat(build.stats, POWER_STAT_KEYS[input.stat])?.before;
  if (baseline === undefined) {
    return {
      baseline_value: 0,
      current_anoint,
      entries: [],
      stat: input.stat,
      used_recipe_filter: true,
    };
  }
  const needle = (input.query ?? "").trim().toLowerCase();
  const entries: AnointRankEntry[] = MOCK_ANOINTS[build.game]
    .filter((candidate) => matchesAnointQuery(candidate, needle))
    .map((candidate) => {
      const delta = (candidate.deltas[input.stat] ?? 0) + 0;
      return {
        delta,
        name: candidate.name,
        node_id: candidate.node_id,
        recipe: candidate.recipe,
        relative_delta: relativeDeltaOf(delta, baseline),
        stats: candidate.stats,
      };
    })
    .toSorted(
      (left, right) =>
        right.delta - left.delta ||
        left.name.localeCompare(right.name) ||
        left.node_id - right.node_id,
    );
  return {
    baseline_value: baseline,
    current_anoint,
    entries,
    stat: input.stat,
    used_recipe_filter: true,
  };
}

const TREE_URL_PREFIX: Readonly<Record<Game, string>> = {
  poe1: "https://www.pathofexile.com/passive-skill-tree/",
  poe2: "https://pathofexile2.com/passive-skill-tree/",
};

function encodeBase64Url(text: string): string {
  return btoa(text).replaceAll("+", "-").replaceAll("/", "_").replace(/[=]+$/u, "");
}

function decodeBase64Url(token: string): string {
  return atob(token.replaceAll("-", "+").replaceAll("_", "/"));
}

/** Deterministic mock official passive skill tree URL export. */
function mockExportTreeUrl(build: BuildView): string {
  const nodes = [...new Set(build.allocated_nodes)].toSorted((left, right) => left - right);
  const payload = encodeBase64Url(JSON.stringify({ game: build.game, nodes }));
  return `${TREE_URL_PREFIX[build.game]}${payload}`;
}

function extractTreeUrlToken(url: string): string {
  const match =
    /^https?:\/\/(?:www\.)?pathofexile2?\.com\/passive-skill-tree\/(?<token>[A-Za-z0-9_-]+)\/?$/u.exec(
      url.trim(),
    );
  const token = match?.groups?.["token"];
  if (token === undefined) {
    throw new Error("invalid passive skill tree URL");
  }
  return token;
}

function parseTreeUrlPayload(token: string): {
  readonly game: Game;
  readonly nodes: readonly number[];
} {
  try {
    const parsed: unknown = JSON.parse(decodeBase64Url(token));
    if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
      throw new Error("invalid payload");
    }
    const { game, nodes } = parsed as { readonly game?: unknown; readonly nodes?: unknown };
    if (
      (game !== "poe1" && game !== "poe2") ||
      !Array.isArray(nodes) ||
      !nodes.every((id): id is number => typeof id === "number")
    ) {
      throw new Error("invalid payload");
    }
    return { game, nodes };
  } catch {
    throw new Error("invalid passive skill tree URL payload");
  }
}

/** The nodes of a mock official passive skill tree URL. */
function mockTreeUrlNodes(build: BuildView, url: string, tree: TreeGraphView): readonly number[] {
  const payload = parseTreeUrlPayload(extractTreeUrlToken(url));
  if (payload.game !== build.game) {
    throw new Error("passive skill tree URL does not match the active game");
  }
  const validIds = new Set(tree.nodes.map((node) => node.id));
  const nodes = [...new Set(payload.nodes)]
    .filter((id) => validIds.has(id))
    .toSorted((left, right) => left - right);
  if (nodes.length === 0) {
    throw new Error("passive skill tree URL contains no valid nodes");
  }
  return nodes;
}

type TreeToolsMockCommands = Pick<
  IpcClient,
  "compareTreeSpecs" | "exportActiveTreeUrl" | "importTreeUrl" | "rankAnoints" | "resetTree"
>;

interface TreeToolsMockContext {
  readonly edit: (fn: (build: BuildView) => BuildView) => BuildView;
  readonly loadedContext: () => { readonly build: BuildView; readonly tree: TreeGraphView };
  readonly requireBuild: () => BuildView;
}

/** Creates the mock IPC handlers for anoint ranking, tree URLs, spec compare, and tree reset. */
function createTreeToolsMockCommands(context: TreeToolsMockContext): TreeToolsMockCommands {
  return {
    compareTreeSpecs: async (baseSpecIndex, targetSpecIndex) =>
      mockCompareTreeSpecs(context.requireBuild(), baseSpecIndex, targetSpecIndex),
    exportActiveTreeUrl: async () => mockExportTreeUrl(context.requireBuild()),
    importTreeUrl: async (url, title) => {
      const { tree } = context.loadedContext();
      return context.edit((build) => {
        const allocated_nodes = mockTreeUrlNodes(build, url, tree);
        const added = createSet(build, { activate: true, kind: "tree_spec", title });
        return copySetSnapshots(added, { ...added, allocated_nodes });
      });
    },
    rankAnoints: async (input) => mockRankAnoints(context.loadedContext().build, input),
    resetTree: async () => {
      const { tree } = context.loadedContext();
      return context.edit((build) => resetTree(build, tree));
    },
  };
}

export { createTreeToolsMockCommands };
