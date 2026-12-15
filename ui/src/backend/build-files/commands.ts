// The IPC commands of saved builds, build files, and links to build sites.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types, unicorn/no-null */

import type {
  BuildFileCommands,
  BuildInputKind,
  BuildLink,
  BuildView,
  Game,
  PickRequest,
  SavedBuildList,
  SharedItem,
  SharedItemCommands,
} from "../types";
import {
  expectNullableNumber,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectRecords,
  expectString,
  invalidResponse,
  parseGameValue,
  parseStringArray,
} from "../validate/primitives";
import { parseBuildImportSummary, parseBuildView } from "../validate/build-view";
import type { Invoke } from "../ipc-commands";
import { createBuildPlannerCommands } from "./planner-commands";
import { createSharedItemSetCommands } from "./item-sets/commands";
import { invokeDialog } from "../ipc-commands";

function parseOptionalBuildLink(value: unknown, command: string): BuildLink | undefined {
  if (value === null || value === undefined) {
    return undefined;
  }
  const obj = expectRecord(value, command, "response");
  return {
    link: expectString(obj, "link", command),
    site: expectString(obj, "site", command),
    url: expectString(obj, "url", command),
  };
}

function parseBuildInputKind(value: unknown, command: string): BuildInputKind {
  const obj = expectRecord(value, command, "response");
  const kind = expectString(obj, "kind", command);
  if (kind === "link") {
    return {
      kind,
      link: expectString(obj, "link", command),
      site: expectString(obj, "site", command),
    };
  }
  if (kind === "code" || kind === "xml" || kind === "invalid") {
    return { kind };
  }
  throw invalidResponse(command, `unknown input kind ${kind}`);
}

function parseText(value: unknown, command: string): string {
  if (typeof value !== "string") {
    throw invalidResponse(command, "expected a string");
  }
  return value;
}

type JsonObject = Readonly<Record<string, unknown>>;

/** The game of a saved build. `null` when the file is not a build. */
function parseOptionalGame(obj: JsonObject, command: string): Game | null {
  if (obj["game"] === null) {
    return null;
  }
  return parseGameValue(obj["game"], command, "game");
}

function parseSavedBuildList(value: unknown, command: string): SavedBuildList {
  const obj = expectRecord(value, command, "response");
  return {
    builds: expectRecords(obj["builds"], command, "saved build").map((build) => ({
      ascend_class_name: expectNullableString(build, "ascend_class_name", command),
      class_name: expectNullableString(build, "class_name", command),
      game: parseOptionalGame(build, command),
      level: expectNullableNumber(build, "level", command),
      modified: expectNullableNumber(build, "modified", command),
      path: expectString(build, "path", command),
    })),
    folders: expectRecords(obj["folders"], command, "saved folder").map((folder) => ({
      modified: expectNullableNumber(folder, "modified", command),
      path: expectString(folder, "path", command),
    })),
  };
}

function parseSharedItems(value: unknown, command: string): readonly SharedItem[] {
  return expectRecords(value, command, "shared item").map((item) => ({
    id: expectNumber(item, "id", command),
    name: expectString(item, "name", command),
    raw: expectString(item, "raw", command),
  }));
}

function createSharedItemCommands(invoke: Invoke): SharedItemCommands {
  return {
    addSharedItem: async (id) =>
      parseBuildView(await invoke("add_shared_item", { id }), "add_shared_item"),
    deleteSharedItem: async (id) =>
      parseSharedItems(await invoke("delete_shared_item", { id }), "delete_shared_item"),
    listSharedItems: async () =>
      parseSharedItems(await invoke("list_shared_items"), "list_shared_items"),
    shareItem: async (itemId) =>
      parseSharedItems(await invoke("share_item", { itemId }), "share_item"),
    shareItemText: async (rawText) =>
      parseSharedItems(await invoke("share_item_text", { rawText }), "share_item_text"),
  };
}

function createBuildFileCommands(invoke: Invoke): BuildFileCommands {
  async function view(command: string, name: string): Promise<BuildView> {
    return parseBuildView(await invoke(command, { name }), command);
  }
  async function savedList(
    command: string,
    args: Record<string, unknown>,
  ): Promise<SavedBuildList> {
    return parseSavedBuildList(await invoke(command, args), command);
  }
  return {
    ...createSharedItemCommands(invoke),
    ...createSharedItemSetCommands(invoke),
    ...createBuildPlannerCommands(invoke),
    checkBuildInput: async (input) =>
      parseBuildInputKind(await invoke("check_build_input", { input }), "check_build_input"),
    closeApp: async () => {
      await invoke("close_app");
    },
    copySaved: async (kind, from, to) => savedList("copy_saved", { from, kind, to }),
    createSavedFolder: async (path) => savedList("create_saved_folder", { path }),
    deleteSaved: async (kind, path) => savedList("delete_saved", { kind, path }),
    downloadBuildLink: async (input) =>
      parseText(await invoke("download_build_link", { input }), "download_build_link"),
    exportBuildFile: async (path) => {
      await invoke("export_build_file", { path });
    },
    findBuildLink: async (input) =>
      parseOptionalBuildLink(await invoke("find_build_link", { input }), "find_build_link"),
    importBuildFile: async (path) =>
      parseBuildImportSummary(await invoke("import_build_file", { path }), "import_build_file"),
    listSavedBuilds: async () =>
      parseSavedBuildList(await invoke("list_saved_builds"), "list_saved_builds"),
    loadSavedBuild: async (name) => view("load_saved_build", name),
    openExternalUrl: async (url) => {
      await invoke("open_external_url", { url });
    },
    pickPath: async (request: PickRequest) => invokeDialog(invoke, request),
    renameSaved: async (kind, from, to) => savedList("rename_saved", { from, kind, to }),
    saveBuild: async (name) => savedList("save_build", { name }),
    takeOpenedLinks: async () =>
      parseStringArray({ links: await invoke("take_opened_links") }, "links", "take_opened_links"),
  };
}

export { createBuildFileCommands };
