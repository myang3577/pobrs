// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props and callbacks in tests use standard Vitest mocks.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import { afterEach, describe, expect, it, vi } from "vitest";
import {
  parseItemCorruptOptions,
  parseItemEnchantments,
  parseItemImplicitOptions,
} from "./mod-dialogs";
import { createIpcClient } from "../../ipc";
import { createMockClient } from "../../mock-backend";

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

describe("mod dialog validators and IPC commands", () => {
  it("validates enchantment and corrupt option payloads", () => {
    const enchantments = {
      skills: [
        {
          skill: "Fireball",
          sources: [
            {
              label: "Eternal Labyrinth",
              lines: ["40% increased Fireball Damage"],
              source_id: "ENDGAME",
            },
          ],
          used_in_build: true,
        },
      ],
      sources: [],
    };
    expect(parseItemEnchantments(enchantments, "item_enchantments")).toStrictEqual(enchantments);
    expect(() => parseItemEnchantments({}, "item_enchantments")).toThrow("item_enchantments");

    const corrupt = {
      can_roll_ranges: true,
      default_source: "Corrupted",
      roll_ranges: [{ current: 1, explicit_index: 0, labels: ["+40 to maximum Life"] }],
      sources: [
        {
          downside_mods: [],
          implicits_locked: false,
          mods: [
            {
              affix_type: "corrupted",
              group: "IncreasedLife",
              id: "CorruptLife",
              label: "+20 to maximum Life",
              level: 1,
              lines: ["+20 to maximum Life"],
            },
          ],
          slot_count: 2,
          source: "Corrupted",
        },
      ],
    };
    expect(parseItemCorruptOptions(corrupt, "item_corrupt_options")).toStrictEqual(corrupt);
    expect(() =>
      parseItemCorruptOptions(
        {
          ...corrupt,
          sources: [
            {
              ...corrupt.sources[0],
              mods: [{ ...corrupt.sources[0]?.mods[0], affix_type: "prefix" }],
            },
          ],
        },
        "item_corrupt_options",
      ),
    ).toThrow("unexpected corrupt affix_type");
  });

  it("validates implicit option payloads", () => {
    const implicits = {
      sources: [
        {
          groups: [
            {
              label: "Fire Resistance",
              mods: [
                {
                  id: "ExarchFire1",
                  label: "+10% to Fire Resistance",
                  lines: ["+10% to Fire Resistance"],
                  unique_title: null,
                },
              ],
            },
          ],
          id: "exarch",
          label: "Searing Exarch",
        },
      ],
    };
    expect(parseItemImplicitOptions(implicits, "item_implicit_options")).toStrictEqual(implicits);
    expect(() =>
      parseItemImplicitOptions(
        { sources: [{ groups: [], id: "unknown", label: "Unknown" }] },
        "item_implicit_options",
      ),
    ).toThrow("unexpected implicit source");
  });

  it("invokes enchant, corrupt, and implicit Tauri commands", async () => {
    const mockBackend = createMockClient();
    await mockBackend.loadGameData("poe1", "/mock/poe1");
    await mockBackend.importBuild("<PathOfBuilding/>", "new");
    const view = await mockBackend.getBuildView();
    const responses = new Map<string, unknown>([
      ["add_item_implicit", view],
      ["corrupt_item", view],
      ["corrupt_item_preview", "Rarity: RARE\nHubris Circlet\nCorrupted"],
      ["corrupt_mod_previews", { slot: null, texts: [] }],
      ["enchant_item", view],
      ["enchant_item_previews", { slot: null, texts: [] }],
      ["implicit_mod_previews", { slot: null, texts: [] }],
      [
        "item_corrupt_options",
        { can_roll_ranges: false, default_source: "Corrupted", roll_ranges: [], sources: [] },
      ],
      ["item_enchantments", { skills: [], sources: [] }],
      ["item_implicit_options", { sources: [] }],
    ]);
    const invoke = vi
      .fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>()
      .mockImplementation(async (cmd) => {
        await Promise.resolve();
        return responses.get(cmd);
      });
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const ipc = createIpcClient();

    await ipc.itemEnchantments(1);
    await ipc.enchantItem(1, 0, "40% increased Fireball Damage");
    await ipc.enchantItemPreviews(1, 0, ["40% increased Fireball Damage"]);
    await ipc.itemCorruptOptions(1);
    await ipc.corruptItem(1, { affix_ids: ["MockLife"], mode: "implicits", source: "Corrupted" });
    await ipc.corruptModPreviews(1, "Corrupted", ["MockLife"]);
    await ipc.corruptItemPreview(1, {
      affix_ids: ["MockLife"],
      mode: "implicits",
      source: "Corrupted",
    });
    await ipc.itemImplicitOptions(1);
    await ipc.addItemImplicit(1, { source: "custom", text: "+5% to Fire Resistance" });
    await ipc.implicitModPreviews(1, "exarch", ["MockExarch"]);

    expect(invoke).toHaveBeenCalledWith("item_enchantments", { itemId: 1 });
    expect(invoke).toHaveBeenCalledWith("enchant_item", {
      itemId: 1,
      line: "40% increased Fireball Damage",
      slot: 0,
    });
    expect(invoke).toHaveBeenCalledWith("corrupt_item", {
      itemId: 1,
      request: { affix_ids: ["MockLife"], mode: "implicits", source: "Corrupted" },
    });
    expect(invoke).toHaveBeenCalledWith("add_item_implicit", {
      itemId: 1,
      request: { source: "custom", text: "+5% to Fire Resistance" },
    });
  });
});
