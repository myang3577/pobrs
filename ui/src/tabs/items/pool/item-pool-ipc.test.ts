// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, vitest/max-expects */

// Indexes, counts, and bounds read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Mock backend and IPC payloads use null for Rust Option::None.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { afterEach, describe, expect, it, vi } from "vitest";
import { parseBuildView, parseItemDiffPreview } from "../../../backend/validate/build-view";
import { DISPLAY_ITEM_ID } from "../../../backend/mock-build/items/display";
import { createIpcClient } from "../../../backend/ipc";
import { createMockClient } from "../../../backend/mock-backend";
import { demoBuild } from "../../../backend/mock-demo";

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

describe("item pool and display item IPC validators and mock backend", () => {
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
    expect(parsed.display_item).toBeNull();
    const badDisplayItem = { ...base, display_item: { id: 1, raw: "x" } };
    expect(() => parseBuildView(badDisplayItem, "get_build_view")).toThrow("display_item");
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

  it("forwards the item pool and display item commands with camelCase args over Tauri IPC", async () => {
    const validBuild = demoBuild("poe1", true);
    const invoke = vi
      .fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>()
      .mockResolvedValue(validBuild);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    await client.addItem("Rarity: RARE\nEye\nCobalt Jewel");
    await client.openBuildItem(10);
    await client.setDisplayItemText("Rarity: RARE\nEye\nCobalt Jewel\n+20 to Strength");
    await client.saveDisplayItem();
    await client.deleteItem(10);

    expect(invoke.mock.calls).toStrictEqual([
      ["add_item", { rawText: "Rarity: RARE\nEye\nCobalt Jewel" }],
      ["open_build_item", { itemId: 10 }],
      ["set_display_item_text", { rawText: "Rarity: RARE\nEye\nCobalt Jewel\n+20 to Strength" }],
      ["save_display_item", {}],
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

  it("keeps display item edits out of the build and its undo history until a save", async () => {
    const client = createMockClient();
    await client.loadGameData("poe1", "/data");
    await client.importBuild("<PathOfBuilding><Build level='90'/></PathOfBuilding>", "new");
    const before = await client.getBuildView();

    const opened = await client.openItemText(
      "Rarity: RARE\nTitan Belt\nLeather Belt\n+75 to maximum Life",
    );
    const edited = await client.updateItemCraft(DISPLAY_ITEM_ID, { quality: 20 });
    expect(edited.display_item?.raw).toContain("Quality: +20%");
    expect([edited.all_items, edited.can_undo]).toStrictEqual([before?.all_items, false]);
    expect(opened.display_item?.saved_id).toBeNull();

    const saved = await client.saveDisplayItem();
    expect(saved.display_item).toBeNull();
    expect(saved.all_items.at(-1)?.raw).toContain("Quality: +20%");
    expect(saved.items.find((item) => item.slot === "Belt")?.title).toContain("Titan Belt");
    expect(saved.can_undo).toBe(true);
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
