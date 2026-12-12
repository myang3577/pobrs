// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */
/* oxlint-disable vitest/max-expects */

import type { BuildView, IpcClient } from "../../types";
import { describe, expect, it } from "vitest";
import { createMockClient } from "../../mock-backend";
import { mockCraftClusterJewel } from "../../mock-build/items/cluster";

async function loadedPoe1Mock(): Promise<IpcClient> {
  const client = createMockClient();
  await client.loadGameData("poe1", "/poe1");
  await client.importBuild("<PathOfBuilding/>", "new");
  return client;
}

function lastItemId(build: BuildView): number {
  const created = build.all_items.at(-1);
  if (created === undefined) {
    throw new Error("expected a created item");
  }
  return created.id;
}

describe("mock affix pool and cluster jewel backend", () => {
  it("supports deterministic PoE 1 and PoE 2 affix pools and apply in mock mode", async () => {
    const client = await loadedPoe1Mock();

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
    await client.importBuild("<PathOfBuilding2/>", "new");
    const poe2Pool = await client.availableItemAffixes(1, { affix_type: "prefix" });
    expect(poe2Pool.groups.some((group) => group.group === "Spirit")).toBe(true);
  });

  it("enforces duplicate-group and full-slot checks while promoting Normal items", async () => {
    const client = await loadedPoe1Mock();

    await expect(client.applyItemAffix(1, { affix_id: "Strength8" })).rejects.toThrow(
      /already has an affix in group 'Strength'/u,
    );

    await client.applyItemAffix(1, { affix_id: "FireResist8" });
    await client.applyItemAffix(1, { affix_id: "ColdResist8" });
    await expect(client.applyItemAffix(1, { affix_id: "MasterFireChaosRes" })).rejects.toThrow(
      /already has 3\/3 suffixes/u,
    );

    const withNormal = await client.addItem("Rarity: NORMAL\nSteel Ring");
    const normalId = lastItemId(withNormal);
    const promoted = await client.applyItemAffix(normalId, { affix_id: "IncreasedLife9" });
    const updated = promoted.all_items.find((item) => item.id === normalId);
    expect(updated?.craft_state.rarity).toBe("RARE");
    expect(updated?.raw).toContain("+(100-109) to maximum Life");
  });

  it("supports PoE 1 cluster crafting in mock mode and rejects PoE 2", async () => {
    const client = await loadedPoe1Mock();

    const catalog = await client.clusterJewelCatalog();
    expect(catalog.jewels.map((jewel) => jewel.size)).toStrictEqual(["Small", "Medium", "Large"]);
    const clusterPool = await client.clusterJewelAffixes(
      "Large Cluster Jewel",
      "affliction_physical_damage",
    );
    expect(clusterPool.notables.some((notable) => notable.name === "Force Multiplier")).toBe(true);

    const crafted = await client.craftClusterJewel({
      base_name: "Large Cluster Jewel",
      extra_affix_ids: [],
      item_level: 84,
      notables: ["Force Multiplier"],
      passive_count: 8,
      skill_id: "affliction_physical_damage",
      sockets: 2,
    });
    const jewel = crafted.all_items.find((item) => item.title.includes("Large Cluster Jewel"));
    expect(jewel?.raw).toContain("Adds 8 Passive Skills");
    expect(jewel?.raw).toContain("1 Added Passive Skill is Force Multiplier");

    await client.loadGameData("poe2", "/poe2");
    await client.importBuild("<PathOfBuilding2/>", "new");
    await expect(client.clusterJewelCatalog()).rejects.toThrow(/Path of Exile 1/u);
  });

  it("validates sockets and item_level, and checks socket size", async () => {
    const client = await loadedPoe1Mock();

    const full = await client.craftClusterJewel({
      base_name: "Large Cluster Jewel",
      extra_affix_ids: [],
      item_level: 84,
      notables: [],
      passive_count: 8,
      skill_id: "affliction_physical_damage",
      sockets: 2,
    });
    expect(full.all_items.at(-1)?.raw).toContain("2 Added Passive Skills are Jewel Sockets");

    const zeroed = await client.craftClusterJewel({
      base_name: "Large Cluster Jewel",
      extra_affix_ids: [],
      item_level: 84,
      notables: [],
      passive_count: 8,
      skill_id: "affliction_physical_damage",
      sockets: 0,
    });
    expect(zeroed.all_items.at(-1)?.raw).not.toContain("Jewel Socket");

    await expect(
      client.craftClusterJewel({
        base_name: "Large Cluster Jewel",
        extra_affix_ids: [],
        item_level: 84,
        notables: [],
        passive_count: 8.5,
        skill_id: "affliction_physical_damage",
        sockets: 2,
      }),
    ).rejects.toThrow(/passive_count/u);
    await expect(
      client.craftClusterJewel({
        base_name: "Large Cluster Jewel",
        extra_affix_ids: [],
        item_level: 84,
        notables: [],
        passive_count: 8,
        skill_id: "affliction_physical_damage",
        sockets: 1.5,
      }),
    ).rejects.toThrow(/sockets/u);
    await expect(
      client.craftClusterJewel({
        base_name: "Large Cluster Jewel",
        extra_affix_ids: [],
        item_level: 10,
        notables: ["Force Multiplier"],
        passive_count: 8,
        skill_id: "affliction_physical_damage",
        sockets: 2,
      }),
    ).rejects.toThrow(/requires item level/u);

    const build: BuildView = {
      ...zeroed,
      jewel_sockets: [
        { item_id: null, item_title: null, node_id: 2491, node_name: "Large Jewel Socket" },
        { item_id: null, item_title: null, node_id: 10_532, node_name: "Medium Jewel Socket" },
        { item_id: null, item_title: null, node_id: 36_634, node_name: "Basic Jewel Socket" },
      ],
    };
    expect(() =>
      mockCraftClusterJewel(build, {
        base_name: "Large Cluster Jewel",
        equip_socket_node_id: 36_634,
        extra_affix_ids: [],
        item_level: 84,
        notables: [],
        passive_count: 8,
        skill_id: "affliction_physical_damage",
        sockets: 2,
      }),
    ).toThrow(/cannot hold a Large Cluster Jewel/u);
    expect(() =>
      mockCraftClusterJewel(build, {
        base_name: "Large Cluster Jewel",
        equip_socket_node_id: 10_532,
        extra_affix_ids: [],
        item_level: 84,
        notables: [],
        passive_count: 8,
        skill_id: "affliction_physical_damage",
        sockets: 2,
      }),
    ).toThrow(/cannot hold a Large Cluster Jewel/u);
    const socketed = mockCraftClusterJewel(build, {
      base_name: "Large Cluster Jewel",
      equip_socket_node_id: 2491,
      extra_affix_ids: [],
      item_level: 84,
      notables: [],
      passive_count: 8,
      skill_id: "affliction_physical_damage",
      sockets: 2,
    });
    expect(socketed.jewel_sockets.find((entry) => entry.node_id === 2491)?.item_id).not.toBeNull();
  });
});
