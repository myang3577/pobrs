// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

import type { BuildView, IpcClient } from "../../types";
import { describe, expect, it } from "vitest";
import { createMockClient } from "../../mock-backend";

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

describe("mock affix pool backend", () => {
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
});
