// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props and callbacks in tests use standard Vitest mocks.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import { afterEach, describe, expect, it, vi } from "vitest";
import { createIpcClient } from "../../ipc";
import { createMockClient } from "../../mock-backend";
import { parseItemAffixPool } from "./index";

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
  sources: ["explicit", "essence"],
  suffix_count: 1,
  total_groups: 1,
  truncated: false,
};

describe("affix pool validators and Tauri IPC", () => {
  it("validates ItemAffixPool", () => {
    expect(parseItemAffixPool(VALID_AFFIX_POOL, "available_item_affixes")).toStrictEqual(
      VALID_AFFIX_POOL,
    );
    expect(
      parseItemAffixPool({ ...VALID_AFFIX_POOL, item_level: null }, "available_item_affixes"),
    ).toStrictEqual({ ...VALID_AFFIX_POOL, item_level: null });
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
  });

  it("forwards affix commands through Tauri invoke", async () => {
    const mock = createMockClient();
    await mock.loadGameData("poe1", "/poe1");
    await mock.importBuild("<PathOfBuilding/>", "new");
    const sampleBuild = await mock.getBuildView();

    const invoke = vi.fn<(command: string, args?: Record<string, unknown>) => Promise<unknown>>();
    invoke.mockResolvedValueOnce(VALID_AFFIX_POOL).mockResolvedValueOnce(sampleBuild);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });

    const client = createIpcClient();
    const pool = await client.availableItemAffixes(1, { affix_type: "prefix", search: "life" });
    await client.applyItemAffix(1, { affix_id: "IncreasedLife9", tag: "fractured" });

    expect(pool.base_name).toBe("Steel Ring");
    expect(invoke).toHaveBeenCalledWith("available_item_affixes", {
      itemId: 1,
      query: { affix_type: "prefix", search: "life" },
    });
    expect(invoke).toHaveBeenCalledWith("apply_item_affix", {
      itemId: 1,
      request: { affix_id: "IncreasedLife9", tag: "fractured" },
    });
  });
});
