// The fixtures and the command list make this file long.
/* oxlint-disable eslint/max-lines */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types, typescript/require-await */

import { afterEach, describe, expect, it, vi } from "vitest";
import { createIpcClient, errorMessage } from "./ipc";
import type { Mock } from "vitest";
import { ringBase } from "../tabs/items/base-picker/base-item-fixture";

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

type InvokeFn = (command: string, args?: Record<string, unknown>) => Promise<unknown>;
type MockInvoke = Mock<InvokeFn>;

const VALID_STATUS = {
  active_build: null,
  active_game: "poe1",
  loaded_games: [],
  poe1: { game: "poe1", target_tree_version: "3_30", upstream_repo: "pob1" },
  poe2: { game: "poe2", target_tree_version: "0_5", upstream_repo: "pob2" },
  restore_errors: [{ dir: null, game: "poe2", message: "no resource directory" }],
};

const VALID_IMPORT = {
  ascend_class_name: null,
  class_name: "Marauder",
  evaluated: false,
  game: "poe1",
  level: 90,
  stats: {},
  warnings: [],
};

const VALID_SKILL_GROUP = {
  active_skill_gems: [],
  active_skill_part_counts: [],
  active_skills: [],
  enabled: true,
  gems: [],
  group_count: null,
  imbued_support: null,
  include_in_full_dps: false,
  is_persistent_buff: false,
  label: null,
  main_active_skill: 1,
  slot: null,
  source: null,
};

const VALID_BUILD_VIEW = {
  active_build_name: null,
  active_config_set: 1,
  active_item_set: 1,
  active_skill_set: 1,
  active_spec: 1,
  all_items: [],
  allocated_nodes: [1],
  allocation_counts: { ascendancy: 0, points: 0, total: 1 },
  ascend_class_name: null,
  bandit: null,
  can_redo: false,
  can_undo: true,
  class_name: "Marauder",
  cluster_graph: { edges: [], nodes: [] },
  config: [],
  config_sets: [{ id: 1, title: "Default" }],
  custom_mod_blocks: [],
  evaluated: true,
  flags: {},
  full_dps_skills: [],
  game: "poe1",
  is_dirty: false,
  item_sets: [{ id: 1, title: "Default" }],
  items: [],
  jewel_items: [{ id: 3, raw: "Rarity: RARE\nBrood Eye\nCobalt Jewel", title: "Brood Eye" }],
  jewel_sockets: [{ item_id: null, item_title: null, node_id: 7, node_name: "Jewel Socket" }],
  level: 90,
  main_socket_group: 1,
  mastery_effects: {},
  notes: "",
  pantheon_major: null,
  pantheon_minor: null,
  skill_sets: [{ id: 1, title: "Default" }],
  skills: [],
  stats: { Life: 100 },
  strings: {},
  supported_breakdown_stats: ["Life"],
  tree_annotations: { anointed_nodes: [], jewel_radii: [], timeless_nodes: [] },
  tree_specs: [{ id: 1, title: "Default" }],
  use_second_weapon_set: false,
  warnings: [],
};

const VALID_TREE = {
  edges: [[1, 2]],
  nodes: [
    {
      ascendancy: false,
      ascendancy_name: null,
      id: 1,
      kind: "start",
      mastery_effects: [],
      name: "Start",
      stats: [],
      x: 0,
      y: 0,
    },
  ],
  version: "3_30",
};

const VALID_BASES = [ringBase("Steel Ring")];
const VALID_UNIQUES = [
  {
    base_lines: [],
    base_name: "Leather Belt",
    default_slot: "Belt",
    item_type: "Belt",
    name: "Headhunter",
    raw: "Rarity: UNIQUE\nHeadhunter\nLeather Belt",
  },
];
const VALID_GEMS = [
  {
    color: "int",
    default_level: 20,
    gem_id: "Metadata/Items/Gems/SkillGemFireball",
    is_support: false,
    name: "Fireball",
    skill_id: "Fireball",
    tags: ["fire", "spell"],
  },
];
const VALID_EXPORT = { share_code: "abc", xml: "<PathOfBuilding/>" };
const VALID_PREVIEW = {
  allocated: true,
  deltas: [{ after: 110, before: 100, delta: 10, stat: "Life" }],
  node_id: 2,
  removed_nodes: [],
};

function responseFor(command: string): unknown {
  switch (command) {
    case "get_app_status":
    case "switch_game":
    case "load_game_data": {
      return VALID_STATUS;
    }
    case "import_build": {
      return VALID_IMPORT;
    }
    case "get_tree_viewport_data": {
      return VALID_TREE;
    }
    case "list_base_items": {
      return VALID_BASES;
    }
    case "list_uniques": {
      return VALID_UNIQUES;
    }
    case "list_gems": {
      return VALID_GEMS;
    }
    case "list_saved_builds":
    case "save_build":
    case "delete_saved_build": {
      return ["alpha", "beta"];
    }
    case "export_build": {
      return VALID_EXPORT;
    }
    case "preview_mastery_effect":
    case "preview_node_toggle":
    case "preview_nodes_allocation": {
      return VALID_PREVIEW;
    }
    default: {
      return VALID_BUILD_VIEW;
    }
  }
}

/** Installs a Tauri `invoke` that resolves to valid shaped payloads for each command. */
function installInvoke(): MockInvoke {
  const invoke: MockInvoke = vi.fn<InvokeFn>();
  invoke.mockImplementation(async (command) => responseFor(command));
  Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
  return invoke;
}

function viewWithGem(gem: Readonly<Record<string, unknown>>): unknown {
  return { ...VALID_BUILD_VIEW, skills: [{ ...VALID_SKILL_GROUP, gems: [gem] }] };
}

describe("ipc client", () => {
  it("calls the Tauri commands with their arguments", async () => {
    const invoke = installInvoke();
    const client = createIpcClient();

    await client.getAppStatus();
    await client.switchGame("poe2");
    await client.importBuild("<PathOfBuilding/>");
    await client.loadGameData("poe1", "/data");
    await client.getBuildView();
    await client.getTreeViewportData("poe2");
    await expect(client.listBaseItems("poe1")).resolves.toStrictEqual(VALID_BASES);
    await expect(client.listUniques("poe1")).resolves.toStrictEqual(VALID_UNIQUES);
    await expect(client.listGems("poe2")).resolves.toStrictEqual(VALID_GEMS);

    expect(invoke.mock.calls).toStrictEqual([
      ["get_app_status"],
      ["switch_game", { game: "poe2" }],
      ["import_build", { input: "<PathOfBuilding/>" }],
      ["load_game_data", { dir: "/data", game: "poe1" }],
      ["get_build_view"],
      ["get_tree_viewport_data", { game: "poe2" }],
      ["list_base_items", { game: "poe1" }],
      ["list_uniques", { game: "poe1" }],
      ["list_gems", { game: "poe2" }],
    ]);
  });

  it("calls the edit, preview, and export commands with camelCase arguments", async () => {
    const invoke = installInvoke();
    const client = createIpcClient();

    await client.togglePassiveNode(42, 1);
    await client.previewNodeToggle(42, 1);
    await client.allocatePassiveNodes([7, 8, 42], 2);
    await client.setMasteryEffect(10, 101);
    await client.setTreeJewel(7, 3);
    await client.setTreeJewel(7, null);
    await client.previewNodesAllocation([7, 8, 42], 2);
    await client.newBuild("poe2");
    await client.setBuildHeader({
      ascendancyName: "Occultist",
      bandit: "Alira",
      className: "Witch",
      level: 95,
    });
    await client.setCharacterChoices({ bandit: "Oak" });
    await client.setCharacterChoices({ pantheonMajor: "None", pantheonMinor: "Gruthkul" });
    await client.setMainSocketGroup(2);
    await client.setActiveSpec(2);
    await client.setActiveItemSet(3);
    await client.setWeaponSwap(true);
    await client.setActiveSkillSet(4);
    await client.setActiveConfigSet(5);
    await client.equipCustomItem("Ring 2", "Rarity: RARE\nRing");
    await client.updateItemText("Ring 2", "Rarity: RARE\nUpdated Ring");
    await client.unequipSlot("Ring 2");
    await client.toggleFlask("Flask 1");
    await client.addSkillGroup("Aura", "Helmet");
    await client.removeSkillGroup(1);
    await client.addGem({ groupIndex: 0, level: 20, nameSpec: "Fireball", quality: 20 });
    await client.updateGem({ gemIndex: 1, groupIndex: 0, level: 21 });
    await client.updateGem({ gemIndex: 1, groupIndex: 0, quality: 10 });
    await client.setGemSkillPart(0, 1, 2);
    await client.setSkillGroupFullDps(0, true);
    await client.setImbuedSupport(0, "Arrogance");
    await client.setImbuedSupport(0, null);
    await client.toggleSkillGroup(1);
    await client.toggleGem(1, 2);
    await client.removeGem(1, 2);
    await client.setConfigInput("enemyLevel", { type: "number", value: 84 });
    await client.setConfigInput("usePowerCharges", { type: "bool", value: true });
    await client.updateNotes("notes");
    await client.exportBuild();
    await client.undoBuild();
    await client.redoBuild();
    await expect(client.listSavedBuilds()).resolves.toStrictEqual(["alpha", "beta"]);
    await client.saveBuild("alpha");
    await client.loadSavedBuild("alpha");
    await client.deleteSavedBuild("alpha");

    expect(invoke.mock.calls).toStrictEqual([
      ["toggle_passive_node", { nodeId: 42, weaponSet: 1 }],
      ["preview_node_toggle", { nodeId: 42, weaponSet: 1 }],
      ["allocate_passive_nodes", { nodeIds: [7, 8, 42], weaponSet: 2 }],
      ["set_mastery_effect", { effectId: 101, nodeId: 10 }],
      ["set_tree_jewel", { itemId: 3, nodeId: 7 }],
      ["set_tree_jewel", { itemId: null, nodeId: 7 }],
      ["preview_nodes_allocation", { nodeIds: [7, 8, 42], weaponSet: 2 }],
      ["new_build", { game: "poe2" }],
      [
        "set_build_header",
        { ascendancyName: "Occultist", bandit: "Alira", className: "Witch", level: 95 },
      ],
      ["set_character_choices", { bandit: "Oak" }],
      ["set_character_choices", { pantheonMajor: "None", pantheonMinor: "Gruthkul" }],
      ["set_main_socket_group", { mainSocketGroup: 2 }],
      ["set_active_spec", { specIndex: 2 }],
      ["set_active_item_set", { setId: 3 }],
      ["set_weapon_swap", { useSecondWeaponSet: true }],
      ["set_active_skill_set", { setId: 4 }],
      ["set_active_config_set", { setId: 5 }],
      ["equip_custom_item", { rawText: "Rarity: RARE\nRing", slot: "Ring 2" }],
      ["update_item_text", { rawText: "Rarity: RARE\nUpdated Ring", slot: "Ring 2" }],
      ["unequip_slot", { slot: "Ring 2" }],
      ["toggle_flask", { slot: "Flask 1" }],
      ["add_skill_group", { label: "Aura", slot: "Helmet" }],
      ["remove_skill_group", { groupIndex: 1 }],
      ["add_gem", { groupIndex: 0, level: 20, nameSpec: "Fireball", quality: 20 }],
      ["update_gem", { gemIndex: 1, groupIndex: 0, patch: { level: 21 } }],
      ["update_gem", { gemIndex: 1, groupIndex: 0, patch: { quality: 10 } }],
      ["set_gem_skill_part", { gemIndex: 1, groupIndex: 0, skillPart: 2 }],
      ["set_skill_group_full_dps", { groupIndex: 0, includeInFullDps: true }],
      ["set_imbued_support", { groupIndex: 0, imbuedSupport: "Arrogance" }],
      ["set_imbued_support", { groupIndex: 0, imbuedSupport: null }],
      ["toggle_skill_group", { groupIndex: 1 }],
      ["toggle_gem", { gemIndex: 2, groupIndex: 1 }],
      ["remove_gem", { gemIndex: 2, groupIndex: 1 }],
      ["set_config_input", { name: "enemyLevel", value: { type: "number", value: 84 } }],
      ["set_config_input", { name: "usePowerCharges", value: { type: "bool", value: true } }],
      ["update_notes", { notes: "notes" }],
      ["export_build"],
      ["undo_build", {}],
      ["redo_build", {}],
      ["list_saved_builds"],
      ["save_build", { name: "alpha" }],
      ["load_saved_build", { name: "alpha" }],
      ["delete_saved_build", { name: "alpha" }],
    ]);
  });

  it("forwards preview_mastery_effect with camelCase arguments", async () => {
    const invoke = installInvoke();
    const client = createIpcClient();
    await client.previewMasteryEffect(10, 101);
    expect(invoke.mock.calls).toStrictEqual([
      ["preview_mastery_effect", { effectId: 101, nodeId: 10 }],
    ]);
  });

  it("reads the remembered data directories and accepts their absence", async () => {
    const invoke = vi.fn<InvokeFn>();
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();
    expect(client.isMock).toBe(false);

    invoke.mockResolvedValueOnce({ ...VALID_STATUS, poe1_data_dir: "/data/poe1" });
    const status = await client.getAppStatus();
    expect([status.poe1_data_dir, status.poe2_data_dir]).toStrictEqual(["/data/poe1", null]);
  });

  it("reads orbit arcs, treats missing arcs as none, and rejects bad arcs", async () => {
    const invoke = vi.fn<InvokeFn>();
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();
    const arc = { from: 1, radius: 162, to: 2, x: 10, y: 20 };

    invoke.mockResolvedValueOnce({ ...VALID_TREE, arcs: [arc] });
    const withArcs = await client.getTreeViewportData("poe1");
    invoke.mockResolvedValueOnce(VALID_TREE);
    const withoutArcs = await client.getTreeViewportData("poe1");
    expect([withArcs?.arcs, withoutArcs?.arcs]).toStrictEqual([[arc], []]);

    invoke.mockResolvedValueOnce({ ...VALID_TREE, arcs: [{ ...arc, radius: "wide" }] });
    await expect(client.getTreeViewportData("poe1")).rejects.toThrow(
      "Invalid IPC response for get_tree_viewport_data: expected 'radius' to be a finite number",
    );
  });

  it("maps a missing build to undefined", async () => {
    const invoke = vi.fn<(command: string) => Promise<unknown>>();
    // Tauri serializes `None` as JSON null.
    invoke.mockResolvedValue(JSON.parse("null"));
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    await expect(createIpcClient().getBuildView()).resolves.toBeUndefined();
  });

  it("rejects malformed Tauri IPC payloads with descriptive errors", async () => {
    const invoke = vi.fn<InvokeFn>();
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    invoke.mockResolvedValueOnce({ ...VALID_STATUS, active_game: "poe3" });
    await expect(client.getAppStatus()).rejects.toThrow(
      "Invalid IPC response for get_app_status: expected 'active_game' to be 'poe1' or 'poe2'",
    );

    invoke.mockResolvedValueOnce("not an object");
    await expect(client.getBuildView()).rejects.toThrow(
      "Invalid IPC response for get_build_view: expected response to be an object",
    );

    invoke.mockResolvedValueOnce({ edges: [], nodes: "bad", version: "3_30" });
    await expect(client.getTreeViewportData("poe1")).rejects.toThrow(
      "Invalid IPC response for get_tree_viewport_data: expected 'nodes' to be an array",
    );

    invoke.mockResolvedValueOnce({ share_code: 123, xml: "<PathOfBuilding/>" });
    await expect(client.exportBuild()).rejects.toThrow(
      "Invalid IPC response for export_build: expected 'share_code' to be a string",
    );

    invoke.mockResolvedValueOnce({ allocated: true, deltas: [], node_id: "bad" });
    await expect(client.previewNodeToggle(1, 0)).rejects.toThrow(
      "Invalid IPC response for preview_node_toggle: expected 'node_id' to be a finite number",
    );
  });

  it("rejects malformed base item payloads", async () => {
    const invoke = vi.fn<InvokeFn>();
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    invoke.mockResolvedValueOnce([{ ...VALID_BASES[0], req_level: "1" }]);
    await expect(client.listBaseItems("poe1")).rejects.toThrow(
      "Invalid IPC response for list_base_items: expected 'req_level' to be a finite number",
    );
  });

  it("rejects malformed unique item payloads", async () => {
    const invoke = vi.fn<InvokeFn>();
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    invoke.mockResolvedValueOnce([{ ...VALID_UNIQUES[0], raw: 1 }]);
    await expect(client.listUniques("poe1")).rejects.toThrow(
      "Invalid IPC response for list_uniques: expected 'raw' to be a string",
    );
    invoke.mockResolvedValueOnce({});
    await expect(client.listUniques("poe1")).rejects.toThrow(
      "Invalid IPC response for list_uniques: expected an array of unique items",
    );
  });

  it("rejects malformed gem payloads", async () => {
    const invoke = vi.fn<InvokeFn>();
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    invoke.mockResolvedValueOnce([{ ...VALID_GEMS[0], color: "red" }]);
    await expect(client.listGems("poe1")).rejects.toThrow(
      "Invalid IPC response for list_gems: expected 'color' to be str, dex, int, or none",
    );
    invoke.mockResolvedValueOnce([{ ...VALID_GEMS[0], default_level: "20" }]);
    await expect(client.listGems("poe1")).rejects.toThrow(
      "Invalid IPC response for list_gems: expected 'default_level' to be a finite number",
    );
    invoke.mockResolvedValueOnce({});
    await expect(client.listGems("poe1")).rejects.toThrow(
      "Invalid IPC response for list_gems: expected an array of gems",
    );
  });

  it("rejects non-finite stat map values and tree edges", async () => {
    const invoke = vi.fn<InvokeFn>();
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    invoke.mockResolvedValueOnce({ ...VALID_BUILD_VIEW, stats: { Life: Number.NaN } });
    await expect(client.getBuildView()).rejects.toThrow(
      "Invalid IPC response for get_build_view: expected 'stats.Life' to be a finite number or null",
    );

    invoke.mockResolvedValueOnce({ ...VALID_TREE, edges: [[1, Number.POSITIVE_INFINITY]] });
    await expect(client.getTreeViewportData("poe1")).rejects.toThrow(
      "Invalid IPC response for get_tree_viewport_data: expected 'edges[0]' elements to be finite numbers",
    );
  });

  it("reads non-finite stat kinds and defaults them to empty", async () => {
    const invoke = vi.fn<InvokeFn>();
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();
    async function nonFiniteOf(payload: unknown): Promise<unknown> {
      invoke.mockResolvedValueOnce(payload);
      const view = await client.getBuildView();
      return view?.non_finite_stats;
    }

    await expect(nonFiniteOf(VALID_BUILD_VIEW)).resolves.toStrictEqual({});
    await expect(nonFiniteOf({ ...VALID_BUILD_VIEW, non_finite_stats: {} })).resolves.toStrictEqual(
      {},
    );
    const kinds = { Down: "-inf", SelfStunChance: "nan", TotalEHP: "inf" };
    await expect(
      nonFiniteOf({ ...VALID_BUILD_VIEW, non_finite_stats: kinds }),
    ).resolves.toStrictEqual(kinds);

    invoke.mockResolvedValueOnce({ ...VALID_BUILD_VIEW, non_finite_stats: { TotalEHP: "∞" } });
    await expect(client.getBuildView()).rejects.toThrow(
      'Invalid IPC response for get_build_view: expected \'non_finite_stats.TotalEHP\' to be "inf", "-inf", or "nan"',
    );
    invoke.mockResolvedValueOnce({ ...VALID_BUILD_VIEW, non_finite_stats: ["TotalEHP"] });
    await expect(client.getBuildView()).rejects.toThrow("non_finite_stats");
  });

  it("reads weapon set nodes and defaults them to empty", async () => {
    const invoke = vi.fn<InvokeFn>();
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    invoke.mockResolvedValueOnce(VALID_BUILD_VIEW);
    const absent = await client.getBuildView();
    expect([absent?.weapon_set1_nodes, absent?.weapon_set2_nodes]).toStrictEqual([[], []]);

    invoke.mockResolvedValueOnce({
      ...VALID_BUILD_VIEW,
      weapon_set1_nodes: [1, 2],
      weapon_set2_nodes: [3],
    });
    const present = await client.getBuildView();
    expect([present?.weapon_set1_nodes, present?.weapon_set2_nodes]).toStrictEqual([[1, 2], [3]]);

    invoke.mockResolvedValueOnce({ ...VALID_BUILD_VIEW, weapon_set1_nodes: ["x"] });
    await expect(client.getBuildView()).rejects.toThrow("weapon_set1_nodes[0]");
  });

  it("reads the skill part fields of a gem and rejects bad ones", async () => {
    const invoke = vi.fn<InvokeFn>();
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();
    const gem = {
      count: 1,
      enabled: true,
      is_support: false,
      level: 20,
      name_spec: "Tornado Shot",
      part_count: 3,
      quality: 0,
      skill_mine_count: null,
      skill_part: 2,
      skill_stage_count: null,
    };
    invoke.mockResolvedValueOnce(viewWithGem(gem));
    const view = await client.getBuildView();
    const read = view?.skills[0]?.gems[0];
    expect([read?.skill_part, read?.part_count]).toStrictEqual([2, 3]);
    invoke.mockResolvedValueOnce(viewWithGem({ ...gem, skill_part: null }));
    const cleared = await client.getBuildView();
    expect(cleared?.skills[0]?.gems[0]?.skill_part).toBeNull();

    invoke.mockResolvedValueOnce(viewWithGem({ ...gem, part_count: "3" }));
    await expect(client.getBuildView()).rejects.toThrow("part_count");
    invoke.mockResolvedValueOnce(viewWithGem({ ...gem, skill_part: "2" }));
    await expect(client.getBuildView()).rejects.toThrow("skill_part");
  });

  it("falls back to the mock outside Tauri", async () => {
    const client = createIpcClient();
    expect(client.isMock).toBe(true);
    const status = await client.getAppStatus();
    expect(status.active_game).toBe("poe1");
    expect(status.loaded_games).toStrictEqual([]);
  });

  it("reads Tauri string errors", () => {
    expect(errorMessage("share code is invalid")).toBe("share code is invalid");
    expect(errorMessage(new Error("boom"))).toBe("boom");
  });
});
