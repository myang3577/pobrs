// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types, unicorn/no-null */

import type {
  AllocMode,
  BuildView,
  CompareCommands,
  ComparedBuilds,
  IpcClient,
  NodeDiffPreview,
  NodePowerRequest,
  PickRequest,
  RankAnointsInput,
} from "./types";
import { parseAnointRankResult, parseNodePowerResult, parseTreeUrl } from "./validate/node-power";
import {
  parseCalcsDifferences,
  parseComparePowerReport,
  parseComparedBuilds,
  parseTreeSpecDiff,
} from "./validate/compare/compare-view";
import {
  parseCalcsInspectView,
  parseItemDiffPreview,
  parseNodeDiffPreview,
  parseOptionalPath,
  parseStatDeltas,
  parseTreeSpecRows,
  parseTreeSpecTooltip,
} from "./validate/build-view";
import {
  parseTimelessFallbackWeights,
  parseTimelessFinderCatalog,
  parseTimelessSeedSearchResult,
} from "./validate/timeless";
import type { SkillCommands } from "./types/gems";
import type { TreeChoiceCommands } from "./types/tree";
import { parseGemTooltip } from "./validate/gems";
import { parseGroupGemStates } from "./validate/gems/group-states";
import { parseMonsterOptions } from "./validate/gems/choices";

type Invoke = (command: string, args?: Record<string, unknown>) => Promise<unknown>;

/** Runs an edit command and returns the updated build view. */
type EditCommand = (command: string, args: Record<string, unknown>) => Promise<BuildView>;

type PassiveCommands = Pick<
  IpcClient,
  | "allocatePassiveNodes"
  | "applyTimelessSeed"
  | "compareTreeSpecs"
  | "computeNodePower"
  | "exportActiveTreeUrl"
  | "findTimelessSeeds"
  | "importTreeUrl"
  | "previewNodeToggle"
  | "previewNodesAllocation"
  | "rankAnoints"
  | "resetTree"
  | "timelessFallbackWeights"
  | "timelessFinderCatalog"
  | "togglePassiveNode"
>;

type TreeChoiceIpcCommands = Pick<
  IpcClient,
  | "changeClass"
  | "previewMasteryEffect"
  | "setMasteryEffect"
  | "setSecondaryAscendancy"
  | "setTreeJewel"
  | keyof TreeChoiceCommands
>;

function createPassiveCommands(invoke: Invoke, edit: EditCommand): PassiveCommands {
  return {
    allocatePassiveNodes: async (nodeIds: readonly number[], weaponSet: AllocMode) =>
      edit("allocate_passive_nodes", { nodeIds, weaponSet }),
    applyTimelessSeed: async (request) => edit("apply_timeless_seed", { request }),
    compareTreeSpecs: async (baseSpecIndex: number, targetSpecIndex: number) =>
      parseTreeSpecDiff(
        await invoke("compare_tree_specs", { baseSpecIndex, targetSpecIndex }),
        "compare_tree_specs",
      ),
    computeNodePower: async (request: NodePowerRequest) =>
      parseNodePowerResult(await invoke("compute_node_power", { request }), "compute_node_power"),
    exportActiveTreeUrl: async () =>
      parseTreeUrl(await invoke("export_active_tree_url"), "export_active_tree_url"),
    findTimelessSeeds: async (request) =>
      parseTimelessSeedSearchResult(
        await invoke("find_timeless_seeds", { request }),
        "find_timeless_seeds",
      ),
    importTreeUrl: async (url: string, title: string) => edit("import_tree_url", { title, url }),
    previewNodeToggle: async (nodeId: number, weaponSet: AllocMode) =>
      parseNodeDiffPreview(
        await invoke("preview_node_toggle", { nodeId, weaponSet }),
        "preview_node_toggle",
      ),
    previewNodesAllocation: async (nodeIds: readonly number[], weaponSet: AllocMode) =>
      parseNodeDiffPreview(
        await invoke("preview_nodes_allocation", { nodeIds, weaponSet }),
        "preview_nodes_allocation",
      ),
    rankAnoints: async ({ anoint, query, stat }: RankAnointsInput) =>
      parseAnointRankResult(
        await invoke("rank_anoints", { anoint, query: query ?? null, stat }),
        "rank_anoints",
      ),
    resetTree: async () => edit("reset_tree", {}),
    timelessFallbackWeights: async (request) =>
      parseTimelessFallbackWeights(
        await invoke("timeless_fallback_weights", { request }),
        "timeless_fallback_weights",
      ),
    timelessFinderCatalog: async (jewelType) =>
      parseTimelessFinderCatalog(
        await invoke("timeless_finder_catalog", { jewelType }),
        "timeless_finder_catalog",
      ),
    togglePassiveNode: async (nodeId: number, weaponSet: AllocMode) =>
      edit("toggle_passive_node", { nodeId, weaponSet }),
  };
}

type TreeChoicePayload = Readonly<Record<string, unknown>> & { readonly kind: string };

/** The choices on passive tree nodes. */
function createTreeChoiceCommands(invoke: Invoke, edit: EditCommand): TreeChoiceIpcCommands {
  async function choose(choice: TreeChoicePayload): Promise<BuildView> {
    return edit("make_tree_choice", { choice });
  }
  async function preview(choice: TreeChoicePayload): Promise<NodeDiffPreview> {
    return parseNodeDiffPreview(
      await invoke("preview_tree_choice", { choice }),
      "preview_tree_choice",
    );
  }
  return {
    changeClass: async ({ ascendancyName, className, connect, nodeId }) =>
      choose({
        ascendancy_name: ascendancyName,
        class_name: className,
        connect,
        kind: "class",
        node_id: nodeId,
      }),
    previewMasteryEffect: async (nodeId, effectId) =>
      preview({ effect_id: effectId, kind: "mastery", node_id: nodeId }),
    previewNodeTattoo: async (nodeId, name) => preview({ kind: "tattoo", name, node_id: nodeId }),
    removeAllTattoos: async () => choose({ kind: "remove_all_tattoos" }),
    setMasteryEffect: async (nodeId, effectId) =>
      choose({ effect_id: effectId, kind: "mastery", node_id: nodeId }),
    setNodeAttribute: async (nodeId, attribute) =>
      choose({ attribute, kind: "node_attribute", node_id: nodeId }),
    setNodeNote: async (nodeId, text) => choose({ kind: "node_note", node_id: nodeId, text }),
    setNodeTattoo: async (nodeId, name) => choose({ kind: "tattoo", name, node_id: nodeId }),
    setNodeVariant: async ({ effectId, mode, nodeId, path }) =>
      choose({
        effect_id: effectId,
        kind: "node_variant",
        node_id: nodeId,
        path,
        weapon_set: mode,
      }),
    setPathAttribute: async (attribute) => choose({ attribute, kind: "path_attribute" }),
    setSecondaryAscendancy: async (id, nodeId) =>
      choose({ id, kind: "secondary_ascendancy", node_id: nodeId }),
    setTreeJewel: async (nodeId, itemId) =>
      choose({ item_id: itemId, kind: "jewel", node_id: nodeId }),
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

/** The gem tooltip, skill choice, monster library, and skill group order commands. */
function createSkillCommands(invoke: Invoke, edit: EditCommand): SkillCommands {
  return {
    getGemTooltip: async (request) =>
      parseGemTooltip(await invoke("get_gem_tooltip", { request }), "get_gem_tooltip"),
    getSkillGroupGemStates: async (groupIndex) =>
      parseGroupGemStates(
        await invoke("get_skill_group_gem_states", { groupIndex }),
        "get_skill_group_gem_states",
      ),
    listMonsters: async (game, library) =>
      parseMonsterOptions(await invoke("list_monsters", { game, library }), "list_monsters"),
    moveSkillGroup: async (fromIndex: number, toIndex: number) =>
      edit("move_skill_group", { fromIndex, toIndex }),
    optimiseSockets: async (groupIndex) => edit("optimise_sockets", { groupIndex }),
    pasteSkillGroup: async (paste) => edit("paste_skill_group", { paste }),
    previewSkillEdit: async (skillEdit) =>
      parseStatDeltas(
        await invoke("preview_skill_edit", { edit: skillEdit }),
        "preview_skill_edit",
      ),
    removeAllSkillGroups: async () => edit("remove_all_skill_groups", {}),
    setGemOptions: async (options) => edit("set_gem_options", { options }),
    setMonsterLibrary: async (library, ids) => edit("set_monster_library", { ids, library }),
    updateCalcsSkillChoices: async ({ groupIndex, activeSkill, choices }) =>
      edit("update_calcs_skill_choices", { activeSkill, choices, groupIndex }),
    updateMainSkillChoices: async (choices) => edit("update_main_skill_choices", { choices }),
  };
}

/** The tree spec list, the spec tooltip, and the preview of one node alone. */
function createTreeSpecCommands(
  invoke: Invoke,
): Pick<IpcClient, "getTreeSpecTooltip" | "listTreeSpecRows" | "previewNodeAlone"> {
  return {
    getTreeSpecTooltip: async (specIndex) =>
      parseTreeSpecTooltip(
        await invoke("get_tree_spec_tooltip", { specIndex }),
        "get_tree_spec_tooltip",
      ),
    listTreeSpecRows: async () =>
      parseTreeSpecRows(await invoke("list_tree_spec_rows"), "list_tree_spec_rows"),
    previewNodeAlone: async (nodeId, weaponSet) =>
      parseNodeDiffPreview(
        await invoke("preview_node_alone", { nodeId, weaponSet }),
        "preview_node_alone",
      ),
  };
}

/** The commands of the Compare tab. Copies to the active build return its view. */
function createCompareCommands(invoke: Invoke, edit: EditCommand): CompareCommands {
  async function compared(
    command: string,
    args: Record<string, unknown> = {},
  ): Promise<ComparedBuilds> {
    return parseComparedBuilds(await invoke(command, args), command);
  }
  return {
    addComparedBuild: async (input, label) => compared("add_compared_build", { input, label }),
    addComparedSavedBuild: async (name) => compared("add_compared_saved_build", { name }),
    compareCalcsDifferences: async (index, primary, other) =>
      parseCalcsDifferences(
        await invoke("compare_calcs_differences", { compared: other, index, primary }),
        "compare_calcs_differences",
      ),
    comparePowerReport: async (index, stat, categories) =>
      parseComparePowerReport(
        await invoke("compare_power_report", { categories, index, stat }),
        "compare_power_report",
      ),
    comparedGroupGemStates: async (index, groupIndex) =>
      parseGroupGemStates(
        await invoke("compared_group_gem_states", { groupIndex, index }),
        "compared_group_gem_states",
      ),
    copyComparedConfig: async (index) => edit("copy_compared_config", { index }),
    copyComparedItem: async (index, place, equip) =>
      edit("copy_compared_item", { equip, index, place }),
    copyComparedSpec: async (index, activate) => edit("copy_compared_spec", { activate, index }),
    editComparedBuild: async (index, change) =>
      compared("edit_compared_build", { edit: change, index }),
    getCompareView: async () => compared("get_compare_view"),
    inspectComparedCalcs: async (index, target, cell) =>
      parseCalcsInspectView(
        await invoke("inspect_compared_calcs", { cell, index, target }),
        "inspect_compared_calcs",
      ),
    previewComparedItem: async (index, place) =>
      parseItemDiffPreview(
        await invoke("preview_compared_item", { index, place }),
        "preview_compared_item",
      ),
    removeComparedBuild: async (index) => compared("remove_compared_build", { index }),
    selectComparedBuild: async (index) => compared("select_compared_build", { index }),
  };
}

export {
  createCompareCommands,
  createPassiveCommands,
  createSkillCommands,
  createTreeChoiceCommands,
  createTreeSpecCommands,
  invokeDialog,
};
export type { EditCommand, Invoke };
