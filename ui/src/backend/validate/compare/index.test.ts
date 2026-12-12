// Node IDs, levels, and stat values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { afterEach, describe, expect, it, vi } from "vitest";
import { createIpcClient } from "../../ipc";
import { parseBuildDiff } from ".";

const COMMAND = "compare_saved_build";
const TREE = {
  added_masteries: [[10, 5]],
  added_nodes: [3],
  ascendancy_changed: true,
  changed_jewels: [5],
  changed_masteries: [{ from_effect: 1, node_id: 11, to_effect: 2 }],
  changed_overrides: [],
  class_changed: false,
  removed_masteries: [],
  removed_nodes: [2],
  shared_node_count: 1,
  weapon_set_diffs: [{ added_nodes: [4], removed_nodes: [], set_number: 1 }],
};
const SUMMARY = {
  base_name: "Steel Ring",
  item_id: 1,
  name: "Doom Bite",
  rarity: "RARE",
  raw_text_changed: true,
};
const ITEM = {
  base_active: true,
  base_summary: SUMMARY,
  kind: "changed",
  slot: "Ring 1",
  target_active: true,
  target_summary: { ...SUMMARY, item_id: 2, name: "Gale Loop" },
};
const GEM = {
  base_enabled: true,
  base_level: 19,
  base_quality: 0,
  kind: "changed",
  name: "Cleave",
  target_enabled: true,
  target_level: 20,
  target_quality: 20,
};
const LIFE = { base_value: 100, delta: 50, key: "Life", relative_delta: 0.5, target_value: 150 };
const DIFF = {
  config: [{ base_value: null, key: "usePowerCharges", kind: "added", target_value: "true" }],
  items: [ITEM],
  level_base: 30,
  level_target: 45,
  same_game: true,
  skills: [
    {
      base_enabled: true,
      base_full_dps: false,
      gem_diffs: [GEM],
      index: 1,
      kind: "changed",
      label: "Cleave",
      target_enabled: true,
      target_full_dps: true,
    },
  ],
  stats: [LIFE, { base_value: 0, delta: 10, key: "Mana", relative_delta: null, target_value: 10 }],
  tree: TREE,
  use_second_weapon_set_base: false,
  use_second_weapon_set_target: false,
};

function withDiff(patch: Readonly<Record<string, unknown>>): Readonly<Record<string, unknown>> {
  return { ...DIFF, ...patch };
}

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

describe("build compare IPC", () => {
  it("sends the saved build name and reads the diff", async () => {
    const invoke = vi.fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>();
    invoke.mockResolvedValue(DIFF);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });

    await expect(createIpcClient().compareSavedBuild("Alpha")).resolves.toStrictEqual(DIFF);
    expect(invoke).toHaveBeenCalledExactlyOnceWith(COMMAND, { name: "Alpha" });
  });

  it("sends the loadout selection with null for kept sets", async () => {
    const invoke = vi.fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>();
    invoke.mockRejectedValue("config set 9 not found");
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });

    const selection = { config_set: 9, item_set: null, skill_set: 2, tree_spec: null };
    await expect(createIpcClient().switchLoadout(selection)).rejects.toBe("config set 9 not found");
    expect(invoke).toHaveBeenCalledExactlyOnceWith("switch_loadout", { selection });
  });

  it.each([
    [withDiff({ same_game: "yes" }), "expected 'same_game' to be a boolean"],
    [withDiff({ level_base: -1 }), "expected 'level_base' to be a non-negative integer"],
    [withDiff({ tree: null }), "expected 'tree' to be an object"],
    [
      withDiff({ tree: { ...TREE, added_masteries: [[10]] } }),
      "expected 'added_masteries[0]' to be a [node, effect] pair",
    ],
    [
      withDiff({ tree: { ...TREE, added_masteries: [[-1, 5]] } }),
      "expected 'added_masteries[0]' to be a [node, effect] pair",
    ],
    [
      withDiff({ tree: { ...TREE, added_masteries: [[10, 1.5]] } }),
      "expected 'added_masteries[0]' to be a [node, effect] pair",
    ],
    [
      withDiff({ tree: { ...TREE, removed_masteries: [[Number.NaN, 5]] } }),
      "expected 'removed_masteries[0]' to be a [node, effect] pair",
    ],
    [
      withDiff({ tree: { ...TREE, removed_masteries: [[10, Number.POSITIVE_INFINITY]] } }),
      "expected 'removed_masteries[0]' to be a [node, effect] pair",
    ],
    [
      withDiff({ skills: [{ ...DIFF.skills[0], gem_diffs: [{ ...GEM, base_level: -1 }] }] }),
      "expected 'base_level' to be a non-negative integer or null",
    ],
    [
      withDiff({ skills: [{ ...DIFF.skills[0], gem_diffs: [{ ...GEM, target_level: 19.5 }] }] }),
      "expected 'target_level' to be a non-negative integer or null",
    ],
    [
      withDiff({
        skills: [{ ...DIFF.skills[0], gem_diffs: [{ ...GEM, base_quality: Number.NaN }] }],
      }),
      "expected 'base_quality' to be a non-negative integer or null",
    ],
    [
      withDiff({
        skills: [
          { ...DIFF.skills[0], gem_diffs: [{ ...GEM, target_quality: Number.POSITIVE_INFINITY }] },
        ],
      }),
      "expected 'target_quality' to be a non-negative integer or null",
    ],
    [
      withDiff({ items: [{ ...ITEM, kind: "moved" }] }),
      "expected 'kind' to be added, removed, or changed",
    ],
    [
      withDiff({ items: [{ ...ITEM, base_summary: "ring" }] }),
      "expected 'base_summary' to be an object",
    ],
    [
      withDiff({ stats: [{ ...LIFE, delta: Number.NaN }] }),
      "expected 'delta' to be a finite number",
    ],
    [withDiff({ config: [{ key: 1 }] }), "expected 'key' to be a string"],
  ])("rejects an invalid response %#", (payload, message) => {
    expect(() => parseBuildDiff(payload, COMMAND)).toThrow(message);
  });
});
