// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types, unicorn/no-null */

import type {
  AffixQuery,
  AllocMode,
  ApplyAffixRequest,
  BuildView,
  ClusterJewelCraftSpec,
  ComparedItem,
  IpcClient,
  ItemCraftPatch,
  NodeDiffPreview,
  PickRequest,
  PowerStat,
  RankAnointsInput,
  VariantSlot,
} from "./types";
import { parseAnointRankResult, parseNodePowerResult, parseTreeUrl } from "./validate/node-power";
import {
  parseClusterJewelAffixPool,
  parseClusterJewelCatalog,
  parseItemAffixPool,
} from "./validate/affixes";
import { parseItemCard, parseItemComparisons } from "./validate/item-craft/item-queries";
import {
  parseItemDiffPreview,
  parseNodeDiffPreview,
  parseOptionalPath,
} from "./validate/build-view";
import { parseTimelessFinderCatalog, parseTimelessSeedSearchResult } from "./validate/timeless";
import type { SkillCommands } from "./types/gems";
import type { TreeChoiceCommands } from "./types/tree";
import { parseGemTooltip } from "./validate/gems";
import { parseTreeSpecDiff } from "./validate/compare";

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
  | "moveTreeSpec"
  | "previewNodeToggle"
  | "previewNodesAllocation"
  | "rankAnoints"
  | "resetTree"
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
    computeNodePower: async (stat: PowerStat, weaponSet: AllocMode) =>
      parseNodePowerResult(
        await invoke("compute_node_power", { stat, weaponSet }),
        "compute_node_power",
      ),
    exportActiveTreeUrl: async () =>
      parseTreeUrl(await invoke("export_active_tree_url"), "export_active_tree_url"),
    findTimelessSeeds: async (request) =>
      parseTimelessSeedSearchResult(
        await invoke("find_timeless_seeds", { request }),
        "find_timeless_seeds",
      ),
    importTreeUrl: async (url: string, title: string) => edit("import_tree_url", { title, url }),
    moveTreeSpec: async (from: number, to: number) => edit("move_tree_spec", { from, to }),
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
    rankAnoints: async ({ query, stat }: RankAnointsInput) =>
      parseAnointRankResult(
        await invoke("rank_anoints", { query: query ?? null, stat }),
        "rank_anoints",
      ),
    resetTree: async () => edit("reset_tree", {}),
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
    setNodeTattoo: async (nodeId, name) => choose({ kind: "tattoo", name, node_id: nodeId }),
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

type ItemCommands = Pick<
  IpcClient,
  | "addItem"
  | "applyItemAffix"
  | "availableItemAffixes"
  | "clusterJewelAffixes"
  | "clusterJewelCatalog"
  | "craftClusterJewel"
  | "deleteItem"
  | "duplicatePoolItem"
  | "equipCustomItem"
  | "equipPoolItem"
  | "compareItem"
  | "itemCard"
  | "previewEquipItem"
  | "previewUpdateItemText"
  | "setCharacterRune"
  | "setItemModRange"
  | "setItemRune"
  | "setItemVariant"
  | "setItemVariantSlot"
  | "toggleFlask"
  | "unequipSlot"
  | "updateItemById"
  | "updateItemCraft"
  | "updateItemText"
>;

function createItemCommands(invoke: Invoke, edit: EditCommand): ItemCommands {
  return {
    addItem: async (rawText: string) => edit("add_item", { rawText }),
    applyItemAffix: async (itemId: number, request: ApplyAffixRequest) =>
      edit("apply_item_affix", { itemId, request }),
    availableItemAffixes: async (itemId: number, query: AffixQuery = {}) =>
      parseItemAffixPool(
        await invoke("available_item_affixes", { itemId, query }),
        "available_item_affixes",
      ),
    clusterJewelAffixes: async (baseName: string, skillId: string) =>
      parseClusterJewelAffixPool(
        await invoke("cluster_jewel_affixes", { baseName, skillId }),
        "cluster_jewel_affixes",
      ),
    clusterJewelCatalog: async () =>
      parseClusterJewelCatalog(await invoke("cluster_jewel_catalog"), "cluster_jewel_catalog"),
    compareItem: async (item: ComparedItem, slot: string | null) =>
      parseItemComparisons(await invoke("compare_item", { item, slot }), "compare_item"),
    craftClusterJewel: async (spec: ClusterJewelCraftSpec) => edit("craft_cluster_jewel", { spec }),
    deleteItem: async (itemId: number) => edit("delete_item", { itemId }),
    duplicatePoolItem: async (itemId: number) => edit("duplicate_pool_item", { itemId }),
    equipCustomItem: async (slot: string, rawText: string) =>
      edit("equip_custom_item", { rawText, slot }),
    equipPoolItem: async (itemId: number, slot: string) =>
      edit("equip_pool_item", { itemId, slot }),
    itemCard: async (rawText: string) =>
      parseItemCard(await invoke("item_card", { rawText }), "item_card"),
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
    setCharacterRune: async (slot: string, runeName: string | null) =>
      edit("set_character_rune", { runeName, slot }),
    setItemModRange: async (itemId: number, lineId: number, value: number) =>
      edit("set_item_mod_range", { itemId, lineId, value }),
    setItemRune: async (itemId: number, socketIndex: number, runeName: string | null) =>
      edit("set_item_rune", { itemId, runeName, socketIndex }),
    setItemVariant: async (itemId: number, variant: number) =>
      edit("set_item_variant", { itemId, variant }),
    setItemVariantSlot: async (itemId: number, slot: VariantSlot, variantId: number) =>
      edit("set_item_variant_slot", { itemId, slot, variantId }),
    toggleFlask: async (slot: string) => edit("toggle_flask", { slot }),
    unequipSlot: async (slot: string) => edit("unequip_slot", { slot }),
    updateItemById: async (itemId: number, rawText: string) =>
      edit("update_item_by_id", { itemId, rawText }),
    updateItemCraft: async (itemId: number, patch: ItemCraftPatch) =>
      edit("update_item_craft", { itemId, patch }),
    updateItemText: async (slot: string, rawText: string) =>
      edit("update_item_text", { rawText, slot }),
  };
}

/** The gem tooltip and skill group order commands. */
function createSkillCommands(invoke: Invoke, edit: EditCommand): SkillCommands {
  return {
    duplicateSkillGroup: async (groupIndex: number) =>
      edit("duplicate_skill_group", { groupIndex }),
    getGemTooltip: async ({ game, gemId, level, nameSpec, quality, skillId }) =>
      parseGemTooltip(
        await invoke("get_gem_tooltip", { game, gemId, level, nameSpec, quality, skillId }),
        "get_gem_tooltip",
      ),
    moveSkillGroup: async (fromIndex: number, toIndex: number) =>
      edit("move_skill_group", { fromIndex, toIndex }),
    pasteSkillGroup: async (paste) => edit("paste_skill_group", { paste }),
  };
}

export {
  createItemCommands,
  createPassiveCommands,
  createSkillCommands,
  createTreeChoiceCommands,
  invokeDialog,
};
export type { Invoke };
