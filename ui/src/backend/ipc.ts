// Tauri names its global with underscores.
/* oxlint-disable eslint/no-underscore-dangle, typescript/no-unsafe-type-assertion */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AddGemInput,
  AllocMode,
  BuildView,
  CalcsSkillTarget,
  ConfigValue,
  CustomModBlockView,
  DuplicateSetInput,
  Game,
  IpcClient,
  LoadoutSelection,
  PassiveAttribute,
  PickRequest,
  RankSupportGemsInput,
  RankUniquesInput,
  SetBuildHeaderInput,
  SetCharacterChoicesInput,
  SetKind,
  UpdateGemInput,
  UpdateSkillGroupInput,
} from "./types";
import {
  createItemCommands,
  createPassiveCommands,
  createSkillCommands,
  invokeDialog,
} from "./ipc-commands";
import {
  parseAppStatus,
  parseBuildImportSummary,
  parseBuildView,
  parseCalcsInspectView,
  parseExportedBuild,
  parseOptionalBuildView,
  parseOptionalStatBreakdown,
  parseOptionalTreeGraphView,
  parseSavedBuildNames,
} from "./validate/build-view";
import {
  parseBaseItemOptions,
  parseGemOptions,
  parseUniqueItemOptions,
} from "./validate/primitives";
import type { Invoke } from "./ipc-commands";
import { createMockClient } from "./mock-backend";
import { parseBuildDiff } from "./validate/compare";
import { parseGameAssetManifest } from "./validate/assets";
import { parseRuneOptions } from "./validate/items";
import { parseSupportRankingResult } from "./validate/gems";
import { parseUniqueRankingResult } from "./validate/item-craft";

interface TauriGlobal {
  readonly __TAURI_INTERNALS__?: { readonly invoke: Invoke };
}

/** Returns the Tauri `invoke` function, or `undefined` in a plain browser or a test. */
function tauriInvoke(): Invoke | undefined {
  const internals = (globalThis as TauriGlobal).__TAURI_INTERNALS__;
  return internals?.invoke;
}

type EditCommands = Omit<
  IpcClient,
  | "getAppStatus"
  | "getBuildView"
  | "getGameAssetManifest"
  | "getStatBreakdown"
  | "getTreeViewportData"
  | "importBuild"
  | "inspectCalcs"
  | "isMock"
  | "listBaseItems"
  | "listGems"
  | "listRunes"
  | "listUniques"
  | "loadGameData"
  | "rankSupportGems"
  | "rankUniquesForSlot"
  | "switchGame"
>;

const MAIN_WEAPON_SET: AllocMode = 0;

/** The edit, preview, and export commands. Each edit returns the updated build view. */
function createEditCommands(invoke: Invoke): EditCommands {
  async function edit(command: string, args: Record<string, unknown>): Promise<BuildView> {
    return parseBuildView(await invoke(command, args), command);
  }
  async function savedNames(
    command: string,
    args: Record<string, unknown>,
  ): Promise<readonly string[]> {
    return parseSavedBuildNames(await invoke(command, args), command);
  }
  return {
    ...createItemCommands(invoke, edit),
    ...createPassiveCommands(invoke, edit),
    ...createSkillCommands(invoke, edit),
    addGem: async (input: AddGemInput) => edit("add_gem", { ...input }),
    addSkillGroup: async (label: string | null, slot: string | null) =>
      edit("add_skill_group", { label, slot }),
    compareSavedBuild: async (name: string) =>
      parseBuildDiff(await invoke("compare_saved_build", { name }), "compare_saved_build"),
    createSet: async (kind: SetKind, title: string | null, activate: boolean) =>
      edit("create_set", { activate, kind, title }),
    deleteSavedBuild: async (name: string) => savedNames("delete_saved_build", { name }),
    deleteSet: async (kind: SetKind, setId: number) => edit("delete_set", { kind, setId }),
    duplicateSet: async (input: DuplicateSetInput) => edit("duplicate_set", { ...input }),
    evaluateSavedBuild: async (name: string) => edit("evaluate_saved_build", { name }),
    exportBuild: async () => parseExportedBuild(await invoke("export_build"), "export_build"),
    exportBuildFile: async (path: string) => {
      await invoke("export_build_file", { path });
    },
    importBuildFile: async (path: string) =>
      parseBuildImportSummary(await invoke("import_build_file", { path }), "import_build_file"),
    listSavedBuilds: async () =>
      parseSavedBuildNames(await invoke("list_saved_builds"), "list_saved_builds"),
    loadSavedBuild: async (name: string) => edit("load_saved_build", { name }),
    newBuild: async (game: Game) => edit("new_build", { game }),
    pickPath: async (request: PickRequest) => invokeDialog(invoke, request),
    redoBuild: async () => edit("redo_build", {}),
    removeConfigInput: async (name: string) => edit("remove_config_input", { name }),
    removeGem: async (groupIndex: number, gemIndex: number) =>
      edit("remove_gem", { gemIndex, groupIndex }),
    removeSkillGroup: async (groupIndex: number) => edit("remove_skill_group", { groupIndex }),
    renameSet: async (kind: SetKind, setId: number, title: string) =>
      edit("rename_set", { kind, setId, title }),
    saveBuild: async (name: string) => savedNames("save_build", { name }),
    setActiveConfigSet: async (setId: number) => edit("set_active_config_set", { setId }),
    setActiveItemSet: async (setId: number) => edit("set_active_item_set", { setId }),
    setActiveSkillSet: async (setId: number) => edit("set_active_skill_set", { setId }),
    setActiveSpec: async (specIndex: number) => edit("set_active_spec", { specIndex }),
    setBuildHeader: async (input: SetBuildHeaderInput) => edit("set_build_header", { ...input }),
    setCharacterChoices: async (input: SetCharacterChoicesInput) =>
      edit("set_character_choices", { ...input }),
    setConfigInput: async (name: string, value: ConfigValue) =>
      edit("set_config_input", { name, value }),
    setCustomModBlocks: async (blocks: readonly CustomModBlockView[]) =>
      edit("set_custom_modifier_blocks", { blocks }),
    setGemSkillPart: async (groupIndex: number, gemIndex: number, skillPart: number) =>
      edit("set_gem_skill_part", { gemIndex, groupIndex, skillPart }),
    setImbuedSupport: async (groupIndex: number, imbuedSupport: string | null) =>
      edit("set_imbued_support", { groupIndex, imbuedSupport }),
    setMainSocketGroup: async (mainSocketGroup: number) =>
      edit("set_main_socket_group", { mainSocketGroup }),
    setMasteryEffect: async (nodeId: number, effectId: number | null) =>
      edit("make_tree_choice", {
        choice: { effect_id: effectId, kind: "mastery", node_id: nodeId },
      }),
    setNodeAttribute: async (nodeId: number, attribute: PassiveAttribute) =>
      edit("make_tree_choice", {
        choice: { attribute, kind: "node_attribute", node_id: nodeId },
      }),
    setPathAttribute: async (attribute: PassiveAttribute) =>
      edit("make_tree_choice", { choice: { attribute, kind: "path_attribute" } }),
    setSkillGroupFullDps: async (groupIndex: number, includeInFullDps: boolean) =>
      edit("set_skill_group_full_dps", { groupIndex, includeInFullDps }),
    setTreeJewel: async (nodeId: number, itemId: number | null) =>
      edit("make_tree_choice", {
        choice: { item_id: itemId, kind: "jewel", node_id: nodeId },
      }),
    setWeaponSwap: async (useSecondWeaponSet: boolean) =>
      edit("set_weapon_swap", { useSecondWeaponSet }),
    switchLoadout: async (selection: LoadoutSelection) => edit("switch_loadout", { selection }),
    toggleGem: async (groupIndex: number, gemIndex: number) =>
      edit("toggle_gem", { gemIndex, groupIndex }),
    toggleSkillGroup: async (groupIndex: number) => edit("toggle_skill_group", { groupIndex }),
    undoBuild: async () => edit("undo_build", {}),
    updateGem: async ({ gemIndex, groupIndex, ...patch }: UpdateGemInput) =>
      edit("update_gem", { gemIndex, groupIndex, patch }),
    updateNotes: async (notes: string) => edit("update_notes", { notes }),
    updateSkillGroup: async ({ groupIndex, ...patch }: UpdateSkillGroupInput) =>
      edit("update_skill_group", { groupIndex, patch }),
  };
}

/** Wraps `invoke` and validates all returned payloads at runtime. */
function createTauriClient(invoke: Invoke): IpcClient {
  return {
    getAppStatus: async () => parseAppStatus(await invoke("get_app_status"), "get_app_status"),
    getBuildView: async () =>
      parseOptionalBuildView(await invoke("get_build_view"), "get_build_view"),
    getGameAssetManifest: async (game: Game) =>
      parseGameAssetManifest(
        await invoke("get_game_asset_manifest", { game }),
        "get_game_asset_manifest",
      ),
    getStatBreakdown: async (stat: string, target?: CalcsSkillTarget) =>
      parseOptionalStatBreakdown(
        await invoke("get_stat_breakdown", { stat, target }),
        "get_stat_breakdown",
      ),
    getTreeViewportData: async (game: Game) =>
      parseOptionalTreeGraphView(
        await invoke("get_tree_viewport_data", { game }),
        "get_tree_viewport_data",
      ),
    importBuild: async (input: string) =>
      parseBuildImportSummary(await invoke("import_build", { input }), "import_build"),
    inspectCalcs: async (target: CalcsSkillTarget) =>
      parseCalcsInspectView(await invoke("inspect_calcs", { target }), "inspect_calcs"),
    isMock: false,
    listBaseItems: async (game: Game) =>
      parseBaseItemOptions(await invoke("list_base_items", { game }), "list_base_items"),
    listGems: async (game: Game) =>
      parseGemOptions(await invoke("list_gems", { game }), "list_gems"),
    listRunes: async (game: Game) =>
      parseRuneOptions(await invoke("list_runes", { game }), "list_runes"),
    listUniques: async (game: Game) =>
      parseUniqueItemOptions(await invoke("list_uniques", { game }), "list_uniques"),
    loadGameData: async (game: Game, dir: string) =>
      parseAppStatus(await invoke("load_game_data", { dir, game }), "load_game_data"),
    rankSupportGems: async ({ groupIndex, level, quality, stat }: RankSupportGemsInput) =>
      parseSupportRankingResult(
        await invoke("rank_support_gems", { groupIndex, level, quality, stat }),
        "rank_support_gems",
      ),
    rankUniquesForSlot: async ({ itemType, query, slot, stat }: RankUniquesInput) =>
      parseUniqueRankingResult(
        await invoke("rank_uniques_for_slot", { itemType, query, slot, stat }),
        "rank_uniques_for_slot",
      ),
    switchGame: async (game: Game) =>
      parseAppStatus(await invoke("switch_game", { game }), "switch_game"),
    ...createEditCommands(invoke),
  };
}

/** Uses the Tauri backend when present, and the in-memory mock otherwise. */
function createIpcClient(): IpcClient {
  const invoke = tauriInvoke();
  if (invoke === undefined) {
    return createMockClient();
  }
  return createTauriClient(invoke);
}

/** Converts a rejected IPC call to display text. Tauri rejects with the error string. */
function errorMessage(error: unknown): string {
  if (error instanceof Error) {
    return error.message;
  }
  return String(error);
}

export { MAIN_WEAPON_SET, createIpcClient, errorMessage };
