// Indexes, counts, and bounds read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Mock backend and IPC payloads use null for Rust Option::None.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types, typescript/require-await */

import { afterEach, describe, expect, it, vi } from "vitest";
import { parseBuildView, parseItemDiffPreview } from "../../../backend/validate/build-view";
import type { BuildView } from "../../../backend/types";
import { createIpcClient } from "../../../backend/ipc";
import { createMockClient } from "../../../backend/mock-backend";
import { demoBuild } from "../../../backend/mock-demo";

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

async function mockIpcResponse(cmd: string, validBuild: BuildView): Promise<unknown> {
  if (cmd === "preview_equip_item" || cmd === "preview_update_item_text") {
    return { deltas: [], slot: "Belt" };
  }
  return validBuild;
}

describe("item diff preview and pool CRUD IPC validators and mock backend", () => {
  it("validates all_items in BuildView payloads", () => {
    const base = demoBuild("poe1", true);
    const parsed = parseBuildView(base, "get_build_view");
    expect(
      parsed.all_items.map((item) => [
        item.equipped_slot,
        item.is_jewel,
        item.used_in_sets,
        item.used_in_specs,
      ]),
    ).toStrictEqual([
      ["Ring 1", false, [1], []],
      [null, true, [], []],
      [null, true, [], []],
    ]);

    const badAllItems = {
      ...base,
      all_items: [{ equipped_slot: null, id: "bad", is_jewel: true, raw: "x", title: "x" }],
    };
    expect(() => parseBuildView(badAllItems, "get_build_view")).toThrow("id");
  });

  it("validates ItemDiffPreview payloads", () => {
    const preview = parseItemDiffPreview(
      {
        deltas: [
          { after: 150, before: 100, delta: 50, improved: true, line: "+50 Life", stat: "Life" },
        ],
        slot: "Belt",
      },
      "preview_equip_item",
    );
    expect(preview).toStrictEqual({
      deltas: [
        { after: 150, before: 100, delta: 50, improved: true, line: "+50 Life", stat: "Life" },
      ],
      slot: "Belt",
    });
    expect(() => parseItemDiffPreview({ deltas: [], slot: 123 }, "preview_equip_item")).toThrow(
      "slot",
    );
  });

  it("forwards item preview and pool CRUD commands with camelCase args over Tauri IPC", async () => {
    const validBuild = demoBuild("poe1", true);
    const invoke = vi
      .fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>()
      .mockImplementation(async (cmd) => mockIpcResponse(cmd, validBuild));
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    await client.previewEquipItem("Belt", "Rarity: NORMAL\nLeather Belt");
    await client.previewUpdateItemText("Ring 1", "Rarity: RARE\nRing\nSteel Ring");
    await client.addItem("Rarity: RARE\nEye\nCobalt Jewel");
    await client.updateItemById(10, "Rarity: RARE\nEye\nCobalt Jewel\n+20 to Strength");
    await client.deleteItem(10);

    expect(invoke.mock.calls).toStrictEqual([
      ["preview_equip_item", { rawText: "Rarity: NORMAL\nLeather Belt", slot: "Belt" }],
      ["preview_update_item_text", { rawText: "Rarity: RARE\nRing\nSteel Ring", slot: "Ring 1" }],
      ["add_item", { rawText: "Rarity: RARE\nEye\nCobalt Jewel" }],
      [
        "update_item_by_id",
        { itemId: 10, rawText: "Rarity: RARE\nEye\nCobalt Jewel\n+20 to Strength" },
      ],
      ["delete_item", { itemId: 10 }],
    ]);
  });

  it("deletes several items with one command", async () => {
    const invoke = vi
      .fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>()
      .mockResolvedValue(demoBuild("poe1", true));
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });

    await createIpcClient().deleteItems([11, 12]);

    expect(invoke.mock.calls).toStrictEqual([["delete_items", { itemIds: [11, 12] }]]);
  });

  it("previews equip diffs without mutating state or undo history in the mock backend", async () => {
    const client = createMockClient();
    await client.loadGameData("poe1", "/data");
    await client.importBuild("<PathOfBuilding><Build level='90'/></PathOfBuilding>", "new");
    const before = await client.getBuildView();

    const preview = await client.previewEquipItem(
      "Belt",
      "Rarity: RARE\nTitan Belt\nLeather Belt\n+75 to maximum Life\n+30 to Strength",
    );
    expect(preview.slot).toBe("Belt");
    expect(preview.deltas.map((entry) => [entry.stat, entry.delta])).toStrictEqual([
      ["Life", 75],
      ["Str", 30],
    ]);

    const after = await client.getBuildView();
    expect([after, after?.can_undo]).toStrictEqual([before, false]);
  });

  it("preserves inactive flask state in mock previewUpdateItemText", async () => {
    const client = createMockClient();
    await client.loadGameData("poe1", "/data");
    await client.importBuild("<PathOfBuilding><Build level='90'/></PathOfBuilding>", "new");
    await client.equipCustomItem("Flask 1", "Rarity: MAGIC\nGranite Flask\n+1500 to Armour");
    await client.toggleFlask("Flask 1");

    const updatedFlask = "Rarity: MAGIC\nGranite Flask\n+1500 to Armour\n+40% to Fire Resistance";
    const updatePreview = await client.previewUpdateItemText("Flask 1", updatedFlask);
    expect(updatePreview.deltas).toStrictEqual([]);

    const equipPreview = await client.previewEquipItem("Flask 1", updatedFlask);
    expect(equipPreview.deltas.map((entry) => entry.stat)).toContain("Armour");
  });

  it("keeps mock used_in_specs synced across Timeless Jewel edits and tree resets", async () => {
    const client = createMockClient();
    await client.loadGameData("poe1", "/data");
    await client.importBuild("<PathOfBuilding><Build level='90'/></PathOfBuilding>", "new");
    await client.allocatePassiveNodes([8], 0);
    await client.setTreeJewel(8, 10);
    await client.createSet("tree_spec", "Spec 2", true);
    await client.allocatePassiveNodes([8], 0);
    const onSpec2 = await client.applyTimelessSeed({
      conqueror: "Doryani",
      devotion_variants: [1, 1],
      jewel_type: 1,
      seed: 100,
      socket_jewel: true,
      socket_node_id: 8,
    });
    const afterReset = await client.resetTree();
    expect([
      onSpec2.all_items.find((item) => item.id === 10)?.used_in_specs,
      afterReset.all_items.find((item) => item.id === 10)?.used_in_specs,
    ]).toStrictEqual([[1], [1]]);
  });
});
