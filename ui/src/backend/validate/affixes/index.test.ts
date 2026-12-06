// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/no-magic-numbers */

// Props and callbacks in tests use standard Vitest mocks.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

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
    expect(parseClusterJewelCatalog(VALID_CLUSTER_CATALOG, "cluster_jewel_catalog")).toStrictEqual(
      VALID_CLUSTER_CATALOG,
    );
    expect(parseClusterJewelAffixPool(VALID_CLUSTER_POOL, "cluster_jewel_affixes")).toStrictEqual(
      VALID_CLUSTER_POOL,
    );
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
    const invoke = vi.fn<(command: string, args?: Record<string, unknown>) => Promise<unknown>>();
    invoke
      .mockResolvedValueOnce(VALID_AFFIX_POOL)
      .mockResolvedValueOnce(VALID_CLUSTER_CATALOG)
      .mockResolvedValueOnce(VALID_CLUSTER_POOL);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });

    const client = createIpcClient();
    const pool = await client.availableItemAffixes(1, { affix_type: "prefix", search: "life" });
    const catalog = await client.clusterJewelCatalog();
    const clusterPool = await client.clusterJewelAffixes(
      "Large Cluster Jewel",
      "affliction_physical_damage",
    );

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
  });

  it("supports deterministic PoE 1 and PoE 2 affix pools and apply in mock mode", async () => {
    const client = createMockClient();
    await client.loadGameData("poe1", "/poe1");
    await client.importBuild("<PathOfBuilding/>");

    const pool = await client.availableItemAffixes(1, {});
    expect([pool.prefix_count, pool.suffix_count, pool.active_groups]).toStrictEqual([
      0,
      1,
      ["Strength"],
    ]);

    const applied = await client.applyItemAffix(1, { affix_id: "IncreasedLife9" });
    expect(applied.items[0]?.raw).toContain("+(100-109) to maximum Life");
    const afterPool = await client.availableItemAffixes(1, {});
    expect([afterPool.prefix_count, afterPool.active_groups]).toStrictEqual([
      1,
      ["Strength", "IncreasedLife"],
    ]);

    await client.loadGameData("poe2", "/poe2");
    await client.importBuild("<PathOfBuilding2/>");
    const poe2Pool = await client.availableItemAffixes(1, { affix_type: "prefix" });
    expect(poe2Pool.groups.some((group) => group.group === "Spirit")).toBe(true);
  });

  it("supports PoE 1 cluster crafting in mock mode and rejects PoE 2", async () => {
    const client = createMockClient();
    await client.loadGameData("poe1", "/poe1");
    await client.importBuild("<PathOfBuilding/>");

    const catalog = await client.clusterJewelCatalog();
    expect(catalog.jewels.map((jewel) => jewel.size)).toStrictEqual(["Small", "Medium", "Large"]);
    const clusterPool = await client.clusterJewelAffixes(
      "Large Cluster Jewel",
      "affliction_physical_damage",
    );
    expect(clusterPool.notables.some((notable) => notable.name === "Force Multiplier")).toBe(true);

    const crafted = await client.craftClusterJewel({
      base_name: "Large Cluster Jewel",
      notables: ["Force Multiplier"],
      passive_count: 8,
      skill_id: "affliction_physical_damage",
      sockets: 2,
    });
    const jewel = crafted.all_items.find((item) => item.title.includes("Large Cluster Jewel"));
    expect(jewel?.raw).toContain("Adds 8 Passive Skills");
    expect(jewel?.raw).toContain("1 Added Passive Skill is Force Multiplier");

    await client.loadGameData("poe2", "/poe2");
    await client.importBuild("<PathOfBuilding2/>");
    await expect(client.clusterJewelCatalog()).rejects.toThrow(/Path of Exile 1/u);
  });
});
