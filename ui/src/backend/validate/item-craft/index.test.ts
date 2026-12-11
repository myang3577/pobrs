// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props and callbacks in tests use standard Vitest mocks.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import { afterEach, describe, expect, it, vi } from "vitest";
import { parseItemCraftState, parseUniqueRankingResult } from "./index";
import { createIpcClient } from "../../ipc";
import { createMockClient } from "../../mock-backend";

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

describe("item craft and unique ranking validators and Tauri IPC", () => {
  it("validates ItemCraftState and UniqueRankingResult payloads", () => {
    const craft = {
      anoint: "Beef",
      base_lines: [],
      base_name: "Steel Ring",
      can_anoint: false,
      can_catalyst: true,
      can_influence: true,
      can_socket: false,
      catalyst: "Fertile",
      catalyst_quality: 20,
      corrupted: true,
      influences: ["Shaper"],
      mirrored: false,
      mods: [{ tag: "crafted", text: "+40 to maximum Life" }],
      name: "Doom Bite",
      quality: 20,
      rarity: "RARE",
      sockets: "R-G-B",
      synthesised: false,
      twice_corrupted: false,
    };
    expect(parseItemCraftState(craft, "get_build_view", "craft_state")).toStrictEqual(craft);
    expect(() => parseItemCraftState({}, "get_build_view", "craft_state")).toThrow(
      "get_build_view",
    );

    const ranking = {
      baseline_value: 4000,
      entries: [
        {
          base_lines: [],
          base_name: "Leather Belt",
          delta: 80,
          item_type: "Belt",
          name: "Headhunter",
          raw: "Rarity: UNIQUE\nHeadhunter\nLeather Belt",
          relative_delta: 0.02,
        },
      ],
      slot: "Belt",
      stat: "life",
      total_candidates: 150,
      truncated: true,
    };
    expect(parseUniqueRankingResult(ranking, "rank_uniques_for_slot")).toStrictEqual(ranking);
    expect(() =>
      parseUniqueRankingResult({ ...ranking, stat: "invalid" }, "rank_uniques_for_slot"),
    ).toThrow("rank_uniques_for_slot");
  });

  it("invokes crafting, variant slot, and pool Tauri commands", async () => {
    const mock = createMockClient();
    await mock.loadGameData("poe1", "/mock/poe1");
    await mock.importBuild("<PathOfBuilding/>");
    const validView = await mock.getBuildView();

    const invoke = vi
      .fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>()
      .mockResolvedValue(validView);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    await client.updateItemCraft(1, { corrupted: true, quality: 20 });
    await client.setItemVariantSlot(1, { alt: 2 }, 3);
    await client.equipPoolItem(1, "Ring 2");
    await client.duplicatePoolItem(1);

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
    expect(invoke).toHaveBeenCalledWith("duplicate_pool_item", { itemId: 1 });
  });

  it("invokes rank_uniques_for_slot over Tauri", async () => {
    const mock = createMockClient();
    await mock.loadGameData("poe1", "/mock/poe1");
    await mock.importBuild("<PathOfBuilding/>");
    const ranking = await mock.rankUniquesForSlot({
      itemType: "Belt",
      query: null,
      slot: "Belt",
      stat: "life",
    });

    const invoke = vi
      .fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>()
      .mockResolvedValue(ranking);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    const ranked = await client.rankUniquesForSlot({
      itemType: "Belt",
      query: "head",
      slot: "Belt",
      stat: "life",
    });

    expect(invoke).toHaveBeenCalledWith("rank_uniques_for_slot", {
      itemType: "Belt",
      query: "head",
      slot: "Belt",
      stat: "life",
    });
    expect(ranked.slot).toBe("Belt");
  });
});
