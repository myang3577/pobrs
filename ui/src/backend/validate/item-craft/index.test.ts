// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props and callbacks in tests use standard Vitest mocks.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import { afterEach, describe, expect, it, vi } from "vitest";
import { createIpcClient } from "../../ipc";
import { createMockClient } from "../../mock-backend";
import { parseItemCraftState } from "./index";

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

describe("item craft validators and item ranking IPC", () => {
  it("validates ItemCraftState payloads", () => {
    const craft = {
      affix_slots: [{ affix_id: "IncreasedLife8", affix_type: "prefix", range: 0.25 }],
      anoint_slots: 0,
      anoints: ["Beef"],
      base_lines: [],
      base_name: "Steel Ring",
      can_catalyst: true,
      can_socket: false,
      catalyst: "Fertile",
      catalyst_quality: 20,
      cluster: null,
      cluster_notable_positions: [{ name: "Wizardry", place: "Back" }],
      corrupted: true,
      foulborn: [],
      influence_options: ["Shaper", "Elder"],
      influences: ["Shaper"],
      mirrored: false,
      mods: [{ tag: "crafted", text: "+40 to maximum Life" }],
      name: "Doom Bite",
      quality: 20,
      rarity: "RARE",
      socket_limits: { abyssal: 0, new_color: "R", selectable: 4 },
      sockets: "R-G-B",
      synthesised: false,
      twice_corrupted: false,
    };
    expect(parseItemCraftState(craft, "get_build_view", "craft_state")).toStrictEqual(craft);
    expect(() => parseItemCraftState({}, "get_build_view", "craft_state")).toThrow(
      "get_build_view",
    );
    const badSlot = {
      ...craft,
      affix_slots: [{ affix_id: null, affix_type: "implicit", range: 0 }],
    };
    expect(() => parseItemCraftState(badSlot, "get_build_view", "craft_state")).toThrow(
      "prefix or suffix",
    );
    const badPlace = { ...craft, cluster_notable_positions: [{ name: "Wizardry", place: "Side" }] };
    expect(() => parseItemCraftState(badPlace, "get_build_view", "craft_state")).toThrow(
      "Front, Back, or End",
    );
  });

  it("invokes crafting, variant slot, and pool Tauri commands", async () => {
    const mock = createMockClient();
    await mock.loadGameData("poe1", "/mock/poe1");
    await mock.importBuild("<PathOfBuilding/>", "new");
    const validView = await mock.getBuildView();

    const invoke = vi
      .fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>()
      .mockResolvedValue(validView);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    await client.updateItemCraft(1, { corrupted: true, quality: 20 });
    await client.setItemVariantSlot(1, { alt: 2 }, 3);
    await client.equipPoolItem(1, "Ring 2");
    await client.sortItemList();

    expect(invoke).toHaveBeenCalledWith("update_item_craft", {
      itemId: 1,
      patch: { corrupted: true, quality: 20 },
    });
    expect(invoke).toHaveBeenCalledWith("set_item_variant_slot", {
      itemId: 1,
      slot: { alt: 2 },
      variantId: 3,
    });
    expect(invoke).toHaveBeenCalledWith("equip_pool_item", { itemId: 1, slot: "Ring 2" });
    expect(invoke).toHaveBeenCalledWith("sort_item_list", {});
  });

  it("invokes rank_items over Tauri", async () => {
    const invoke = vi
      .fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>()
      .mockResolvedValue([80, null]);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    await expect(client.rankItems("Life", ["A", "B"], "Belt")).resolves.toStrictEqual([80, null]);
    expect(invoke).toHaveBeenCalledWith("rank_items", {
      slot: "Belt",
      stat: "Life",
      texts: ["A", "B"],
    });
    invoke.mockResolvedValue(["80"]);
    await expect(client.rankItems("Life", ["A"], null)).rejects.toThrow("rank_items");
  });
});
