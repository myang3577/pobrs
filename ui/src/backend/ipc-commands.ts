// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AllocMode, BuildView, IpcClient, PickRequest, PowerStat } from "./types";
import {
  parseItemDiffPreview,
  parseNodeDiffPreview,
  parseNodePowerResult,
  parseOptionalPath,
} from "./validate/build-view";

type Invoke = (command: string, args?: Record<string, unknown>) => Promise<unknown>;

/** Runs an edit command and returns the updated build view. */
type EditCommand = (command: string, args: Record<string, unknown>) => Promise<BuildView>;

type PassiveCommands = Pick<
  IpcClient,
  | "allocatePassiveNodes"
  | "computeNodePower"
  | "previewNodeToggle"
  | "previewNodesAllocation"
  | "togglePassiveNode"
>;

function createPassiveCommands(invoke: Invoke, edit: EditCommand): PassiveCommands {
  return {
    allocatePassiveNodes: async (nodeIds: readonly number[], weaponSet: AllocMode) =>
      edit("allocate_passive_nodes", { nodeIds, weaponSet }),
    computeNodePower: async (stat: PowerStat, weaponSet: AllocMode) =>
      parseNodePowerResult(
        await invoke("compute_node_power", { stat, weaponSet }),
        "compute_node_power",
      ),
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
    togglePassiveNode: async (nodeId: number, weaponSet: AllocMode) =>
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

type ItemCommands = Pick<
  IpcClient,
  | "addItem"
  | "deleteItem"
  | "equipCustomItem"
  | "previewEquipItem"
  | "previewUpdateItemText"
  | "setItemModRange"
  | "setItemRune"
  | "setItemVariant"
  | "toggleFlask"
  | "unequipSlot"
  | "updateItemById"
  | "updateItemText"
>;

function createItemCommands(invoke: Invoke, edit: EditCommand): ItemCommands {
  return {
    addItem: async (rawText: string) => edit("add_item", { rawText }),
    deleteItem: async (itemId: number) => edit("delete_item", { itemId }),
    equipCustomItem: async (slot: string, rawText: string) =>
      edit("equip_custom_item", { rawText, slot }),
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
    setItemModRange: async (itemId: number, lineId: number, value: number) =>
      edit("set_item_mod_range", { itemId, lineId, value }),
    setItemRune: async (itemId: number, socketIndex: number, runeName: string | null) =>
      edit("set_item_rune", { itemId, runeName, socketIndex }),
    setItemVariant: async (itemId: number, variant: number) =>
      edit("set_item_variant", { itemId, variant }),
    toggleFlask: async (slot: string) => edit("toggle_flask", { slot }),
    unequipSlot: async (slot: string) => edit("unequip_slot", { slot }),
    updateItemById: async (itemId: number, rawText: string) =>
      edit("update_item_by_id", { itemId, rawText }),
    updateItemText: async (slot: string, rawText: string) =>
      edit("update_item_text", { rawText, slot }),
  };
}

export { createItemCommands, createPassiveCommands, invokeDialog };
export type { Invoke };
