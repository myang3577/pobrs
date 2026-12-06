// Tauri names its global with underscores.
/* oxlint-disable eslint/no-underscore-dangle, typescript/no-unsafe-type-assertion */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AddGemInput,
  AllocMode,
  BuildView,
  ConfigValue,
  CustomModBlockView,
  DuplicateSetInput,
  Game,
  IpcClient,
  PickRequest,
  SetBuildHeaderInput,
  SetCharacterChoicesInput,
  SetKind,
  UpdateGemInput,
  UpdateSkillGroupInput,
} from "./types";
import {
  parseAppStatus,
  parseBuildImportSummary,
  parseBuildView,
  parseExportedBuild,
  parseItemDiffPreview,
  parseNodeDiffPreview,
  parseOptionalBuildView,
  parseOptionalPath,
  parseOptionalStatBreakdown,
  parseOptionalTreeGraphView,
  parseSavedBuildNames,
} from "./validators";
import {
  parseBaseItemOptions,
  parseGemOptions,
  parseUniqueItemOptions,
} from "./validate/primitives";
import { createMockClient } from "./mock-backend";

type Invoke = (command: string, args?: Record<string, unknown>) => Promise<unknown>;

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
  | "getStatBreakdown"
  | "getTreeViewportData"
  | "importBuild"
  | "isMock"
  | "listBaseItems"
  | "listGems"
  | "listUniques"
  | "loadGameData"
  | "switchGame"
>;

const MAIN_WEAPON_SET: AllocMode = 0;

type PassiveCommands = Pick<
  IpcClient,
  "allocatePassiveNodes" | "previewNodeToggle" | "previewNodesAllocation" | "togglePassiveNode"
>;

function createPassiveCommands(
  invoke: Invoke,
  edit: (command: string, args: Record<string, unknown>) => Promise<BuildView>,
): PassiveCommands {
  return {
    allocatePassiveNodes: async (
      nodeIds: readonly number[],
      weaponSet: AllocMode = MAIN_WEAPON_SET,
    ) => edit("allocate_passive_nodes", { nodeIds, weaponSet }),
    previewNodeToggle: async (nodeId: number, weaponSet: AllocMode = MAIN_WEAPON_SET) =>
      parseNodeDiffPreview(
        await invoke("preview_node_toggle", { nodeId, weaponSet }),
        "preview_node_toggle",
      ),
    previewNodesAllocation: async (
      nodeIds: readonly number[],
      weaponSet: AllocMode = MAIN_WEAPON_SET,
    ) =>
      parseNodeDiffPreview(
        await invoke("preview_nodes_allocation", { nodeIds, weaponSet }),
        "preview_nodes_allocation",
      ),
    togglePassiveNode: async (nodeId: number, weaponSet: AllocMode = MAIN_WEAPON_SET) =>
      edit("toggle_passive_node", { nodeId, weaponSet }),
  };
}

const XML_DIALOG_FILTERS = [{ extensions: ["xml"], name: "Path of Building XML" }];

function openDialogOptions(request: PickRequest): Record<string, unknown> {
  if (request.kind === "directory") {
    return { directory: true, multiple: false, title: request.title };
  }
  return { directory: false, filters: XML_DIALOG_FILTERS, multiple: false, title: request.title };
}

async function invokeDialog(invoke: Invoke, request: PickRequest): Promise<string | undefined> {
  if (request.kind === "save-xml") {
    const raw = await invoke("plugin:dialog|save", {
      options: { filters: XML_DIALOG_FILTERS, title: request.title },
    });
    return parseOptionalPath(raw, "plugin:dialog|save");
  }
  const raw = await invoke("plugin:dialog|open", { options: openDialogOptions(request) });
  return parseOptionalPath(raw, "plugin:dialog|open");
}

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
    ...createPassiveCommands(invoke, edit),
    addGem: async (input: AddGemInput) => edit("add_gem", { ...input }),
    addItem: async (rawText: string) => edit("add_item", { rawText }),
    addSkillGroup: async (label: string | null, slot: string | null) =>
      edit("add_skill_group", { label, slot }),
    createSet: async (kind: SetKind, title: string | null, activate: boolean) =>
      edit("create_set", { activate, kind, title }),
    deleteItem: async (itemId: number) => edit("delete_item", { itemId }),
    deleteSavedBuild: async (name: string) => savedNames("delete_saved_build", { name }),
    deleteSet: async (kind: SetKind, setId: number) => edit("delete_set", { kind, setId }),
    duplicateSet: async (input: DuplicateSetInput) => edit("duplicate_set", { ...input }),
    equipCustomItem: async (slot: string, rawText: string) =>
      edit("equip_custom_item", { rawText, slot }),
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
    previewEquipItem: async (slot: string, rawText: string) =>
      parseItemDiffPreview(
        await invoke("preview_equip_item", { rawText, slot }),
        "preview_equip_item",
      ),
    previewUpdateItemText: async (slot: string, rawText: string) =>
      parseItemDiffPreview(
        await invoke("preview_update_item_text", { rawText, slot }),
        "preview_update_item_text",
      ),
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
      edit("set_mastery_effect", { effectId, nodeId }),
    setSkillGroupFullDps: async (groupIndex: number, includeInFullDps: boolean) =>
      edit("set_skill_group_full_dps", { groupIndex, includeInFullDps }),
    setTreeJewel: async (nodeId: number, itemId: number | null) =>
      edit("set_tree_jewel", { itemId, nodeId }),
    setWeaponSwap: async (useSecondWeaponSet: boolean) =>
      edit("set_weapon_swap", { useSecondWeaponSet }),
    toggleFlask: async (slot: string) => edit("toggle_flask", { slot }),
    toggleGem: async (groupIndex: number, gemIndex: number) =>
      edit("toggle_gem", { gemIndex, groupIndex }),
    toggleSkillGroup: async (groupIndex: number) => edit("toggle_skill_group", { groupIndex }),
    undoBuild: async () => edit("undo_build", {}),
    unequipSlot: async (slot: string) => edit("unequip_slot", { slot }),
    updateGem: async ({ gemIndex, groupIndex, ...patch }: UpdateGemInput) =>
      edit("update_gem", { gemIndex, groupIndex, patch }),
    updateItemById: async (itemId: number, rawText: string) =>
      edit("update_item_by_id", { itemId, rawText }),
    updateItemText: async (slot: string, rawText: string) =>
      edit("update_item_text", { rawText, slot }),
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
    getStatBreakdown: async (stat: string) =>
      parseOptionalStatBreakdown(
        await invoke("get_stat_breakdown", { stat }),
        "get_stat_breakdown",
      ),
    getTreeViewportData: async (game: Game) =>
      parseOptionalTreeGraphView(
        await invoke("get_tree_viewport_data", { game }),
        "get_tree_viewport_data",
      ),
    importBuild: async (input: string) =>
      parseBuildImportSummary(await invoke("import_build", { input }), "import_build"),
    isMock: false,
    listBaseItems: async (game: Game) =>
      parseBaseItemOptions(await invoke("list_base_items", { game }), "list_base_items"),
    listGems: async (game: Game) =>
      parseGemOptions(await invoke("list_gems", { game }), "list_gems"),
    listUniques: async (game: Game) =>
      parseUniqueItemOptions(await invoke("list_uniques", { game }), "list_uniques"),
    loadGameData: async (game: Game, dir: string) =>
      parseAppStatus(await invoke("load_game_data", { dir, game }), "load_game_data"),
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

export { createIpcClient, errorMessage };
