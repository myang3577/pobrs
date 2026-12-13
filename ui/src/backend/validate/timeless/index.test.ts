// Test cases use full IPC payloads with numeric fixture ids and nulls.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, eslint/no-ternary */
/* oxlint-disable unicorn/no-null, vitest/max-expects */

import type {
  ApplyTimelessSeedRequest,
  Game,
  IpcClient,
  TimelessFinderCatalog,
  TimelessSeedSearchRequest,
} from "../../types";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  parseTimelessFallbackWeights,
  parseTimelessFinderCatalog,
  parseTimelessSeedSearchResult,
} from ".";
import type { Invoke } from "../../ipc-commands";
import { createIpcClient } from "../../ipc";
import { createMockClient } from "../../mock-backend";

const CATALOG = "timeless_finder_catalog";
const SEARCH = "find_timeless_seeds";
const APPLY = "apply_timeless_seed";
const LETHAL_PRIDE = 2;
const SOCKET = 8;
const REQUEST: TimelessSeedSearchRequest = {
  allocated_only: false,
  conqueror: "Kaom",
  fallback_filters: [],
  filters: [
    { min_weight: 0, mod_id: "karui_notable_double_damage", second_weight: 1, weight: 2.5 },
  ],
  jewel_type: LETHAL_PRIDE,
  node_distance: 0,
  protected_nodes: [],
  socket_node_id: SOCKET,
  unweighted_desired_ids: [],
};
const APPLY_REQUEST: ApplyTimelessSeedRequest = {
  conqueror: "Kaom",
  devotion_variants: [1, 1],
  jewel_type: LETHAL_PRIDE,
  seed: 10_500,
  socket_jewel: true,
  socket_node_id: SOCKET,
};

async function loadedMock(game: Game = "poe1"): Promise<IpcClient> {
  const client = createMockClient();
  await client.loadGameData(game, "/data");
  await client.importBuild(game === "poe1" ? "<PathOfBuilding/>" : "<PathOfBuilding2/>", "new");
  return client;
}

function conquerorNamesOf(catalog: TimelessFinderCatalog, id: number): readonly string[] {
  const jewel = catalog.jewel_types.find((entry) => entry.id === id);
  return (jewel?.conquerors ?? []).map((entry) => entry.name);
}

function abyssVariantOf(
  catalog: TimelessFinderCatalog,
  id: number,
): readonly [string | null | undefined, string | undefined] {
  const conqueror = catalog.jewel_types.find((entry) => entry.id === id)?.conquerors[0];
  return [conqueror?.keystone, conqueror?.variant_text];
}

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

describe("timeless finder IPC", () => {
  it("passes command arguments and parses a catalog, search result, and updated build", async () => {
    const mock = await loadedMock();
    await mock.togglePassiveNode(SOCKET, 0);
    const catalog = await mock.timelessFinderCatalog(LETHAL_PRIDE);
    const search = await mock.findTimelessSeeds(REQUEST);
    const build = await mock.applyTimelessSeed(APPLY_REQUEST);
    const invoke = vi.fn<Invoke>();
    invoke
      .mockResolvedValueOnce(catalog)
      .mockResolvedValueOnce(search)
      .mockResolvedValueOnce(build);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });

    const client = createIpcClient();
    await expect(client.timelessFinderCatalog(LETHAL_PRIDE)).resolves.toStrictEqual(catalog);
    await expect(client.findTimelessSeeds(REQUEST)).resolves.toStrictEqual(search);
    await expect(client.applyTimelessSeed(APPLY_REQUEST)).resolves.toStrictEqual(build);
    expect(invoke.mock.calls).toStrictEqual([
      [CATALOG, { jewelType: LETHAL_PRIDE }],
      [SEARCH, { request: REQUEST }],
      [APPLY, { request: APPLY_REQUEST }],
    ]);
  });

  it("passes the fallback request and parses negative weights", async () => {
    const weights = [
      { min_weight: 0, mod_id: "karui_notable_strength", second_weight: 1, weight: -1.25 },
    ];
    const invoke = vi.fn<Invoke>().mockResolvedValueOnce(weights);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });

    const request = { jewel_type: LETHAL_PRIDE, stat: "Str" };
    await expect(createIpcClient().timelessFallbackWeights(request)).resolves.toStrictEqual(
      weights,
    );
    expect(invoke.mock.calls).toStrictEqual([["timeless_fallback_weights", { request }]]);
    expect(() => parseTimelessFallbackWeights({}, "fallback")).toThrow("array");
    expect(() =>
      parseTimelessFallbackWeights([{ mod_id: "a", second_weight: 1, weight: 1 }], "fallback"),
    ).toThrow("min_weight");
  });

  it("rejects missing nullable values and malformed nested catalog fields", async () => {
    const mock = await loadedMock();
    const catalog = await mock.timelessFinderCatalog(LETHAL_PRIDE);
    expect(() =>
      parseTimelessFinderCatalog(
        {
          ...catalog,
          sockets: [{ ...catalog.sockets[0], current_jewel: undefined }],
        },
        CATALOG,
      ),
    ).toThrow("current_jewel");
    expect(() =>
      parseTimelessFinderCatalog(
        {
          ...catalog,
          jewel_types: [{ ...catalog.jewel_types[0], seed_step: 0 }],
        },
        CATALOG,
      ),
    ).toThrow("seed_step");
    expect(() =>
      parseTimelessFinderCatalog(
        {
          ...catalog,
          searchable_mods: [{ ...catalog.searchable_mods[0], stat_lines: [5] }],
        },
        CATALOG,
      ),
    ).toThrow("stat_lines");
  });

  it("rejects non-finite scores and invalid counts and matched nodes", async () => {
    const mock = await loadedMock();
    const search = await mock.findTimelessSeeds(REQUEST);
    const [row] = search.results;
    expect(() =>
      parseTimelessSeedSearchResult(
        {
          ...search,
          results: [{ ...row, total_score: Number.POSITIVE_INFINITY }],
        },
        SEARCH,
      ),
    ).toThrow("total_score");
    expect(() =>
      parseTimelessSeedSearchResult(
        {
          ...search,
          results: [{ ...row, matched_count: 1.5 }],
        },
        SEARCH,
      ),
    ).toThrow("matched_count");
    expect(() =>
      parseTimelessSeedSearchResult(
        {
          ...search,
          results: [{ ...row, matches: [{ ...row?.matches[0], allocated: "yes" }] }],
        },
        SEARCH,
      ),
    ).toThrow("allocated");
  });
});

describe("timeless finder browser backend", () => {
  it("ranks scores and ties, limits results, and respects minimum weights", async () => {
    const mock = await loadedMock();
    const result = await mock.findTimelessSeeds({
      ...REQUEST,
      filters: [
        ...REQUEST.filters,
        { min_weight: 0, mod_id: "karui_notable_strength", second_weight: 1, weight: 4 },
      ],
    });
    expect(result.results.map(({ seed, total_score }) => [seed, total_score])).toStrictEqual([
      [10_000, 4],
      [10_500, 2.5],
      [12_000, 2.5],
    ]);
    const strict = await mock.findTimelessSeeds({
      ...REQUEST,
      filters: [
        { min_weight: 2, mod_id: "karui_notable_double_damage", second_weight: 1, weight: 1 },
      ],
    });
    expect(strict.results).toStrictEqual([]);
  });

  it("uses a signed desired weight as a penalty", async () => {
    const mock = await loadedMock();
    const positive = await mock.findTimelessSeeds(REQUEST);
    expect(positive.total_matches).toBeGreaterThan(0);
    const penalty = await mock.findTimelessSeeds({
      ...REQUEST,
      filters: REQUEST.filters.map((filter) => ({ ...filter, weight: -filter.weight })),
    });
    expect(penalty.total_matches).toBe(0);
  });

  it("counts only allocated hits without changing which passives roll the mod", async () => {
    const mock = await loadedMock();
    const request = {
      ...REQUEST,
      conqueror: "Doryani",
      filters: [{ min_weight: 0, mod_id: "vaal_notable_life", second_weight: 1, weight: 1 }],
      jewel_type: 1,
    };
    const all = await mock.findTimelessSeeds(request);
    expect(all.results.some((row) => row.matches.some((node) => !node.allocated))).toBe(true);
    const allocated = await mock.findTimelessSeeds({ ...request, allocated_only: true });
    expect(allocated.results.length).toBeGreaterThan(0);
    expect(allocated.results.flatMap((row) => row.matches).every((node) => node.allocated)).toBe(
      true,
    );
  });

  it("adds a new item each time and sockets it only with Socket Jewel", async () => {
    const mock = await loadedMock();
    const pooled = await mock.applyTimelessSeed(APPLY_REQUEST);
    expect(pooled.jewel_sockets).toStrictEqual([]);
    expect(pooled.all_items.at(-1)?.raw).toContain(
      "Commanded leadership over 10500 warriors under Kaom",
    );
    await mock.undoBuild();
    await mock.togglePassiveNode(SOCKET, 0);
    const unsocketed = await mock.applyTimelessSeed({ ...APPLY_REQUEST, socket_jewel: false });
    expect(unsocketed.jewel_sockets.map((entry) => entry.item_id)).toStrictEqual([null]);
    await mock.undoBuild();
    const socketed = await mock.applyTimelessSeed(APPLY_REQUEST);
    const replaced = await mock.applyTimelessSeed({ ...APPLY_REQUEST, seed: 12_000 });
    expect(replaced.all_items).toHaveLength(socketed.all_items.length + 1);
    expect(replaced.jewel_sockets.map((entry) => entry.item_id)).toStrictEqual([
      replaced.all_items.at(-1)?.id,
    ]);
    expect(replaced.tree_annotations.timeless_nodes[0]?.stats).toStrictEqual([
      "5% chance to deal Double Damage",
    ]);
    const catalog = await mock.timelessFinderCatalog(LETHAL_PRIDE);
    expect(catalog.sockets[0]?.current_jewel).toBe("Lethal Pride");
    await expect(mock.undoBuild()).resolves.toStrictEqual({ ...socketed, can_redo: true });
  });

  it("exposes 3 current conquerors in upstream order, Abyssal keystones, and accepts legacy names", async () => {
    const mock = await loadedMock();
    const catalog = await mock.timelessFinderCatalog(1);

    expect(conquerorNamesOf(catalog, 1)).toStrictEqual(["Doryani", "Xibaqua", "Mazcotl"]);
    expect(conquerorNamesOf(catalog, 2)).toStrictEqual(["Kaom", "Rakiata", "Akoya"]);
    expect(conquerorNamesOf(catalog, 3)).toStrictEqual(["Asenath", "Nasima", "Balbala"]);
    expect(conquerorNamesOf(catalog, 4)).toStrictEqual(["Avarius", "Dominus", "Maxarius"]);
    expect(conquerorNamesOf(catalog, 5)).toStrictEqual(["Cadiro", "Victario", "Caspiro"]);
    expect(conquerorNamesOf(catalog, 6)).toStrictEqual(["Vorana", "Uhtred", "Medved"]);

    const abyssVariants = [7, 8, 9, 10, 11].map((id) => abyssVariantOf(catalog, id));
    expect(abyssVariants).toStrictEqual([
      ["Overwhelming Hate", "Tecrod (Overwhelming Hate)"],
      ["Weighted Exchange", "Ulaman (Weighted Exchange)"],
      ["Reconstructed Essence", "Kurgal (Reconstructed Essence)"],
      ["The Loyal Few", "Amanamu (The Loyal Few)"],
      [null, "Zorath"],
    ]);

    const legacySearch = await mock.findTimelessSeeds({ ...REQUEST, conqueror: "Kiloava" });
    expect(legacySearch.results.length).toBeGreaterThan(0);
  });

  it("rejects all finder commands in PoE 2", async () => {
    const mock = await loadedMock("poe2");
    await expect(mock.timelessFinderCatalog(LETHAL_PRIDE)).rejects.toThrow("Path of Exile 1");
    await expect(mock.findTimelessSeeds(REQUEST)).rejects.toThrow("Path of Exile 1");
    await expect(mock.applyTimelessSeed(APPLY_REQUEST)).rejects.toThrow("Path of Exile 1");
  });
});
