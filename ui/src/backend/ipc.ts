// Tauri names its global with underscores.
/* oxlint-disable eslint/no-underscore-dangle, typescript/no-unsafe-type-assertion */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AddGemInput,
  AllocMode,
  BuildFileCommands,
  BuildView,
  CalcsSkillTarget,
  ConfigValue,
  CustomModBlockView,
  DuplicateSetInput,
  Game,
  IpcClient,
  LoadoutEdit,
  LoadoutSelection,
  PartyEdit,
  RankGemsInput,
  ReplaceGemInput,
  SetBuildHeaderInput,
  SetCharacterChoicesInput,
  SetKind,
  UpdateGemInput,
  UpdateSkillGroupInput,
} from "./types";
import {
  createCompareCommands,
  createPassiveCommands,
  createSkillCommands,
  createTreeChoiceCommands,
  createTreeSpecCommands,
} from "./ipc-commands";
import {
  parseAppStatus,
  parseBuildImportSummary,
  parseBuildView,
  parseCalcsInspectView,
  parseCellBreakdown,
  parseConfigPreview,
  parseConfigSections,
  parseExportedBuild,
  parseModBrowserEntries,
  parseModLineSupport,
  parseOptionalBuildView,
  parseOptionalStatBreakdown,
  parseOptionalTreeGraphView,
  parseViewStateChanged,
} from "./validate/build-view";
import {
  parseBaseItemOptions,
  parseRanking,
  parseRareItems,
  parseRuneOptions,
  parseUniqueItemOptions,
} from "./validate/item-craft/item-lists";
import { parseGemLevel, parseGemRankingResult } from "./validate/gems";
import type { Invoke } from "./ipc-commands";
import { createBuildFileCommands } from "./build-files/commands";
import { createItemCommands } from "./ipc-item-commands";
import { createMockClient } from "./mock-backend";
import { parseGameAssetManifest } from "./validate/assets";
import { parseGemOptions } from "./validate/primitives";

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
  | keyof BuildFileCommands
  | "getAppStatus"
  | "getBuildView"
  | "getChosenGemLevel"
  | "getGameAssetManifest"
  | "getSidebarBreakdown"
  | "getStatBreakdown"
  | "getTreeViewportData"
  | "importBuild"
  | "inspectCalcs"
  | "isMock"
  | "checkCustomModLines"
  | "listBaseItems"
  | "listConfigOptions"
  | "listModBrowserEntries"
  | "previewConfigValue"
  | "previewCustomModBlock"
  | "listGems"
  | "listRunes"
  | "listRares"
  | "listUniques"
  | "listViscera"
  | "loadGameData"
  | "rankGems"
  | "rankItems"
  | "switchGame"
>;

const MAIN_WEAPON_SET: AllocMode = 0;

/** The edit, preview, and export commands. Each edit returns the updated build view. */
function createEditCommands(invoke: Invoke): EditCommands {
  async function edit(command: string, args: Record<string, unknown>): Promise<BuildView> {
    return parseBuildView(await invoke(command, args), command);
  }
  return {
    ...createCompareCommands(invoke, edit),
    ...createItemCommands(invoke, edit),
    ...createPassiveCommands(invoke, edit),
    ...createSkillCommands(invoke, edit),
    ...createTreeChoiceCommands(invoke, edit),
    ...createTreeSpecCommands(invoke),
    addGem: async (input: AddGemInput) => edit("add_gem", { ...input }),
    addSkillGroup: async (label: string | null, slot: string | null) =>
      edit("add_skill_group", { label, slot }),
    convertAllTreeSpecs: async (version: string) => edit("convert_all_tree_specs", { version }),
    convertTreeSpec: async (version: string, keepOriginal: boolean) =>
      edit("convert_tree_spec", { keepOriginal, version }),
    createSet: async (kind: SetKind, title: string | null, activate: boolean) =>
      edit("create_set", { activate, kind, title }),
    deleteSet: async (kind: SetKind, setId: number) => edit("delete_set", { kind, setId }),
    duplicateSet: async (input: DuplicateSetInput) => edit("duplicate_set", { ...input }),
    editLoadout: async (loadoutEdit: LoadoutEdit) => edit("edit_loadout", { edit: loadoutEdit }),
    editParty: async (partyEdit: PartyEdit) => edit("edit_party", { edit: partyEdit }),
    exportBuild: async () => parseExportedBuild(await invoke("export_build"), "export_build"),
    moveSet: async (kind: SetKind, from: number, to: number) =>
      edit("move_set", { from, kind, to }),
    newBuild: async (game: Game) => edit("new_build", { game }),
    redoBuild: async () => edit("redo_build", {}),
    removeConfigInput: async (name: string) => edit("remove_config_input", { name }),
    removeGem: async (groupIndex: number, gemIndex: number) =>
      edit("remove_gem", { gemIndex, groupIndex }),
    removeSkillGroup: async (groupIndex: number) => edit("remove_skill_group", { groupIndex }),
    renameSet: async (kind: SetKind, setId: number, title: string) =>
      edit("rename_set", { kind, setId, title }),
    replaceGem: async (input: ReplaceGemInput) => edit("replace_gem", { ...input }),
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
    setImbuedSupport: async (groupIndex: number, imbuedSupport: string | null) =>
      edit("set_imbued_support", { groupIndex, imbuedSupport }),
    setMainSocketGroup: async (mainSocketGroup: number) =>
      edit("set_main_socket_group", { mainSocketGroup }),
    setSkillGroupFullDps: async (groupIndex: number, includeInFullDps: boolean) =>
      edit("set_skill_group_full_dps", { groupIndex, includeInFullDps }),
    setViewState: async (change) =>
      parseViewStateChanged(await invoke("set_view_state", { change })),
    setWeaponSet: async (weaponSet: number) => edit("set_weapon_set", { weaponSet }),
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
    checkCustomModLines: async (game: Game, lines: readonly string[]) =>
      parseModLineSupport(
        await invoke("check_custom_mod_lines", { game, lines }),
        "check_custom_mod_lines",
      ),
    getAppStatus: async () => parseAppStatus(await invoke("get_app_status"), "get_app_status"),
    getBuildView: async () =>
      parseOptionalBuildView(await invoke("get_build_view"), "get_build_view"),
    getChosenGemLevel: async (gemId: string) =>
      parseGemLevel(await invoke("get_chosen_gem_level", { gemId }), "get_chosen_gem_level"),
    getGameAssetManifest: async (game: Game) =>
      parseGameAssetManifest(
        await invoke("get_game_asset_manifest", { game }),
        "get_game_asset_manifest",
      ),
    getSidebarBreakdown: async (key: string) =>
      parseCellBreakdown(await invoke("get_sidebar_breakdown", { key }), "get_sidebar_breakdown"),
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
    importBuild: async (input, target, importLink) =>
      parseBuildImportSummary(
        await invoke("import_build", {
          importLink,
          input,
          target,
        }),
        "import_build",
      ),
    inspectCalcs: async (target: CalcsSkillTarget, cell?: string) =>
      parseCalcsInspectView(await invoke("inspect_calcs", { cell, target }), "inspect_calcs"),
    isMock: false,
    listBaseItems: async (game: Game) =>
      parseBaseItemOptions(await invoke("list_base_items", { game }), "list_base_items"),
    listConfigOptions: async (game: Game) =>
      parseConfigSections(await invoke("list_config_options", { game }), "list_config_options"),
    listGems: async (game: Game) =>
      parseGemOptions(await invoke("list_gems", { game }), "list_gems"),
    listModBrowserEntries: async (game: Game) =>
      parseModBrowserEntries(
        await invoke("list_mod_browser_entries", { game }),
        "list_mod_browser_entries",
      ),
    listRares: async (game: Game) =>
      parseRareItems(await invoke("list_rares", { game }), "list_rares"),
    listRunes: async (game: Game) =>
      parseRuneOptions(await invoke("list_runes", { game }), "list_runes"),
    listUniques: async (game: Game) =>
      parseUniqueItemOptions(await invoke("list_uniques", { game }), "list_uniques"),
    listViscera: async (game: Game) =>
      parseRareItems(await invoke("list_viscera", { game }), "list_viscera"),
    loadGameData: async (game: Game, dir: string) =>
      parseAppStatus(await invoke("load_game_data", { dir, game }), "load_game_data"),
    previewConfigValue: async (id, value) =>
      parseConfigPreview(
        await invoke("preview_config_value", { id, value }),
        "preview_config_value",
      ),
    previewCustomModBlock: async (index, enabled) =>
      parseConfigPreview(
        await invoke("preview_custom_mod_block", { enabled, index }),
        "preview_custom_mod_block",
      ),
    rankGems: async ({ gemIndex, groupIndex, stat }: RankGemsInput) =>
      parseGemRankingResult(await invoke("rank_gems", { gemIndex, groupIndex, stat }), "rank_gems"),
    rankItems: async (stat: string, texts: readonly string[], slot: string | null) =>
      parseRanking(await invoke("rank_items", { slot, stat, texts }), "rank_items"),
    switchGame: async (game: Game) =>
      parseAppStatus(await invoke("switch_game", { game }), "switch_game"),
    ...createBuildFileCommands(invoke),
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
