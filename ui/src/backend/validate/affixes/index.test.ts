// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props and callbacks in tests use standard Vitest mocks.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, vitest/max-expects */

import { afterEach, describe, expect, it, vi } from "vitest";
import { parseClusterJewelAffixPool, parseClusterJewelCatalog, parseItemAffixPool } from "./index";
import { createIpcClient } from "../../ipc";
import { createMockClient } from "../../mock-backend";

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

const VALID_GROUP = {
  affix_type: "prefix",
  display_label: "+(70-79) to maximum Life",
  group: "IncreasedLife",
  mod_tags: ["resource", "life"],
  source: "explicit",
  tiers: [
    {
      affix_name: "Virile",
      id: "IncreasedLife8",
      level: 54,
      lines: ["+(70-79) to maximum Life"],
      weight: 1000,
    },
  ],
};

const VALID_AFFIX_POOL = {
  active_groups: ["Strength"],
  base_name: "Steel Ring",
  groups: [VALID_GROUP],
  item_id: 1,
  item_level: 84,
  max_prefixes: 3,
  max_suffixes: 3,
  prefix_count: 0,
  suffix_count: 1,
  total_groups: 1,
  truncated: false,
};

const VALID_CLUSTER_CATALOG = {
  jewels: [
    {
      base_name: "Large Cluster Jewel",
      max_nodes: 12,
      max_notables: 3,
      max_sockets: 2,
      min_nodes: 8,
      size: "Large",
      skills: [
        {
          enchant: ["Added Small Passive Skills grant: 12% increased Physical Damage"],
          id: "affliction_physical_damage",
          name: "Physical Damage",
          stats: ["12% increased Physical Damage"],
          tag: "affliction_physical_damage",
        },
      ],
    },
  ],
};

const VALID_CLUSTER_POOL = {
  base_name: "Large Cluster Jewel",
  notables: [
    {
      affix_type: "prefix",
      id: "AfflictionNotableForceMultiplier",
      level: 50,
      mod_tags: ["physical"],
      name: "Force Multiplier",
      weight: 250,
    },
  ],
  prefixes: [
    {
      ...VALID_GROUP,
      display_label: "Added Small Passive Skills have 25% increased effect",
      group: "AfflictionJewelSmallPassivesEffect",
      source: "cluster_jewel",
    },
  ],
  skill_id: "affliction_physical_damage",
  skill_name: "Physical Damage",
  suffixes: [],
};

describe("affix pool and cluster jewel validators and Tauri IPC", () => {
  it("validates ItemAffixPool, ClusterJewelCatalog, and ClusterJewelAffixPool", () => {
    expect(parseItemAffixPool(VALID_AFFIX_POOL, "available_item_affixes")).toStrictEqual(
      VALID_AFFIX_POOL,
    );
    expect(
      parseItemAffixPool({ ...VALID_AFFIX_POOL, item_level: null }, "available_item_affixes"),
    ).toStrictEqual({ ...VALID_AFFIX_POOL, item_level: null });
    expect(parseClusterJewelCatalog(VALID_CLUSTER_CATALOG, "cluster_jewel_catalog")).toStrictEqual(
      VALID_CLUSTER_CATALOG,
    );
    expect(parseClusterJewelAffixPool(VALID_CLUSTER_POOL, "cluster_jewel_affixes")).toStrictEqual(
      VALID_CLUSTER_POOL,
    );
  });

  it("rejects fractional, negative, out-of-range, and non-finite numeric fields", () => {
    const badCounts = [
      { ...VALID_AFFIX_POOL, prefix_count: -1 },
      { ...VALID_AFFIX_POOL, suffix_count: 1.5 },
      { ...VALID_AFFIX_POOL, max_prefixes: Number.POSITIVE_INFINITY },
      { ...VALID_AFFIX_POOL, total_groups: Number.MAX_SAFE_INTEGER + 1 },
      { ...VALID_AFFIX_POOL, item_id: 4_294_967_296 },
      { ...VALID_AFFIX_POOL, item_level: -1 },
      { ...VALID_AFFIX_POOL, item_level: 1.5 },
      { ...VALID_AFFIX_POOL, item_level: 65_536 },
      { ...VALID_AFFIX_POOL, item_level: Number.NaN },
      {
        ...VALID_AFFIX_POOL,
        groups: [{ ...VALID_GROUP, tiers: [{ ...VALID_GROUP.tiers[0], level: 1.5 }] }],
      },
      {
        ...VALID_AFFIX_POOL,
        groups: [{ ...VALID_GROUP, tiers: [{ ...VALID_GROUP.tiers[0], weight: -10 }] }],
      },
      {
        ...VALID_AFFIX_POOL,
        groups: [{ ...VALID_GROUP, tiers: [{ ...VALID_GROUP.tiers[0], weight: 4_294_967_296 }] }],
      },
    ];
    for (const payload of badCounts) {
      expect(() => parseItemAffixPool(payload, "available_item_affixes")).toThrow(/integer/u);
    }

    const [baseJewel] = VALID_CLUSTER_CATALOG.jewels;
    const badCatalogs = [
      { jewels: [{ ...baseJewel, min_nodes: -1 }] },
      { jewels: [{ ...baseJewel, max_nodes: 256 }] },
      { jewels: [{ ...baseJewel, max_notables: 1.5 }] },
      { jewels: [{ ...baseJewel, max_sockets: Number.NaN }] },
    ];
    for (const payload of badCatalogs) {
      expect(() => parseClusterJewelCatalog(payload, "cluster_jewel_catalog")).toThrow(/integer/u);
    }

    const [baseNotable] = VALID_CLUSTER_POOL.notables;
    const badClusterPools = [
      { ...VALID_CLUSTER_POOL, notables: [{ ...baseNotable, level: -1 }] },
      { ...VALID_CLUSTER_POOL, notables: [{ ...baseNotable, level: 65_536 }] },
      { ...VALID_CLUSTER_POOL, notables: [{ ...baseNotable, weight: 1.5 }] },
      { ...VALID_CLUSTER_POOL, notables: [{ ...baseNotable, weight: Number.POSITIVE_INFINITY }] },
    ];
    for (const payload of badClusterPools) {
      expect(() => parseClusterJewelAffixPool(payload, "cluster_jewel_affixes")).toThrow(
        /integer/u,
      );
    }
  });

  it("rejects malformed affix types, sources, and missing fields", () => {
    expect(() =>
      parseItemAffixPool(
        { ...VALID_AFFIX_POOL, groups: [{ ...VALID_GROUP, affix_type: "unknown" }] },
        "available_item_affixes",
      ),
    ).toThrow(/affix type/u);
    expect(() =>
      parseItemAffixPool(
        { ...VALID_AFFIX_POOL, groups: [{ ...VALID_GROUP, source: "bad_source" }] },
        "available_item_affixes",
      ),
    ).toThrow(/affix source/u);
    expect(() =>
      parseClusterJewelCatalog({ jewels: [{ base_name: "Large" }] }, "cluster_jewel_catalog"),
    ).toThrow(/cluster_jewel_catalog/u);
    expect(() =>
      parseClusterJewelAffixPool(
        {
          ...VALID_CLUSTER_POOL,
          notables: [{ ...VALID_CLUSTER_POOL.notables[0], affix_type: "bogus" }],
        },
        "cluster_jewel_affixes",
      ),
    ).toThrow(/affix type/u);
  });

  it("forwards all 5 affix and cluster jewel commands through Tauri invoke", async () => {
    const mock = createMockClient();
    await mock.loadGameData("poe1", "/poe1");
    await mock.importBuild("<PathOfBuilding/>");
    const sampleBuild = await mock.getBuildView();

    const invoke = vi.fn<(command: string, args?: Record<string, unknown>) => Promise<unknown>>();
    invoke
      .mockResolvedValueOnce(VALID_AFFIX_POOL)
      .mockResolvedValueOnce(VALID_CLUSTER_CATALOG)
      .mockResolvedValueOnce(VALID_CLUSTER_POOL)
      .mockResolvedValueOnce(sampleBuild)
      .mockResolvedValueOnce(sampleBuild)
      .mockResolvedValueOnce(sampleBuild)
      .mockResolvedValueOnce(sampleBuild);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });

    const client = createIpcClient();
    const pool = await client.availableItemAffixes(1, { affix_type: "prefix", search: "life" });
    const catalog = await client.clusterJewelCatalog();
    const clusterPool = await client.clusterJewelAffixes(
      "Large Cluster Jewel",
      "affliction_physical_damage",
    );
    await client.applyItemAffix(1, { affix_id: "IncreasedLife9", tag: "fractured" });

    const omittedSockets = {
      base_name: "Large Cluster Jewel",
      passive_count: 8,
      skill_id: "affliction_physical_damage",
    };
    const nullSockets = { ...omittedSockets, sockets: null };
    const zeroSockets = { ...omittedSockets, sockets: 0 };
    await client.craftClusterJewel(omittedSockets);
    await client.craftClusterJewel(nullSockets);
    await client.craftClusterJewel(zeroSockets);

    expect([pool.base_name, catalog.jewels.length, clusterPool.notables[0]?.name]).toStrictEqual([
      "Steel Ring",
      1,
      "Force Multiplier",
    ]);
    expect(invoke).toHaveBeenCalledWith("available_item_affixes", {
      itemId: 1,
      query: { affix_type: "prefix", search: "life" },
    });
    expect(invoke).toHaveBeenCalledWith("cluster_jewel_catalog");
    expect(invoke).toHaveBeenCalledWith("cluster_jewel_affixes", {
      baseName: "Large Cluster Jewel",
      skillId: "affliction_physical_damage",
    });
    expect(invoke).toHaveBeenCalledWith("apply_item_affix", {
      itemId: 1,
      request: { affix_id: "IncreasedLife9", tag: "fractured" },
    });
    expect(invoke).toHaveBeenCalledWith("craft_cluster_jewel", { spec: omittedSockets });
    expect(invoke).toHaveBeenCalledWith("craft_cluster_jewel", { spec: nullSockets });
    expect(invoke).toHaveBeenCalledWith("craft_cluster_jewel", { spec: zeroSockets });
  });
});
