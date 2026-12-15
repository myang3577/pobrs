import type { SharedItemSet, SharedItemSetCommands } from "./types";
import {
  expectNumber,
  expectRecords,
  expectString,
  parseStringArray,
} from "../../validate/primitives";
import type { Invoke } from "../../ipc-commands";
import { parseBuildView } from "../../validate/build-view";

function parseSharedItemSets(value: unknown, command: string): readonly SharedItemSet[] {
  return expectRecords(value, command, "shared item set").map((set) => ({
    id: expectNumber(set, "id", command),
    slots: parseStringArray(set, "slots", command),
    title: expectString(set, "title", command),
  }));
}

function createSharedItemSetCommands(invoke: Invoke): SharedItemSetCommands {
  return {
    addSharedItemSet: async (id, position) =>
      parseBuildView(await invoke("add_shared_item_set", { id, position }), "add_shared_item_set"),
    editSharedItemSet: async (edit) =>
      parseSharedItemSets(await invoke("edit_shared_item_set", { edit }), "edit_shared_item_set"),
    listSharedItemSets: async (game) =>
      parseSharedItemSets(await invoke("list_shared_item_sets", { game }), "list_shared_item_sets"),
    shareItemSet: async (id, position) =>
      parseSharedItemSets(await invoke("share_item_set", { id, position }), "share_item_set"),
  };
}

export { createSharedItemSetCommands };
