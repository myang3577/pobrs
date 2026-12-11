// The IPC commands of saved builds, build files, and links to build sites.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildFileCommands, BuildLink, BuildView, PickRequest } from "../types";
import { expectRecord, expectString, invalidResponse } from "../validate/primitives";
import {
  parseBuildImportSummary,
  parseBuildView,
  parseSavedBuildNames,
} from "../validate/build-view";
import type { Invoke } from "../ipc-commands";
import { invokeDialog } from "../ipc-commands";
import { parseBuildDiff } from "../validate/compare";

function parseOptionalBuildLink(value: unknown, command: string): BuildLink | undefined {
  if (value === null || value === undefined) {
    return undefined;
  }
  const obj = expectRecord(value, command, "response");
  return { site: expectString(obj, "site", command), url: expectString(obj, "url", command) };
}

function parseText(value: unknown, command: string): string {
  if (typeof value !== "string") {
    throw invalidResponse(command, "expected a string");
  }
  return value;
}

function createBuildFileCommands(invoke: Invoke): BuildFileCommands {
  async function view(command: string, name: string): Promise<BuildView> {
    return parseBuildView(await invoke(command, { name }), command);
  }
  async function savedNames(
    command: string,
    args: Record<string, unknown>,
  ): Promise<readonly string[]> {
    return parseSavedBuildNames(await invoke(command, args), command);
  }
  return {
    compareSavedBuild: async (name) =>
      parseBuildDiff(await invoke("compare_saved_build", { name }), "compare_saved_build"),
    deleteSavedBuild: async (name) => savedNames("delete_saved_build", { name }),
    downloadBuildLink: async (input) =>
      parseText(await invoke("download_build_link", { input }), "download_build_link"),
    evaluateSavedBuild: async (name) => view("evaluate_saved_build", name),
    exportBuildFile: async (path) => {
      await invoke("export_build_file", { path });
    },
    findBuildLink: async (input) =>
      parseOptionalBuildLink(await invoke("find_build_link", { input }), "find_build_link"),
    importBuildFile: async (path) =>
      parseBuildImportSummary(await invoke("import_build_file", { path }), "import_build_file"),
    listSavedBuilds: async () =>
      parseSavedBuildNames(await invoke("list_saved_builds"), "list_saved_builds"),
    loadSavedBuild: async (name) => view("load_saved_build", name),
    pickPath: async (request: PickRequest) => invokeDialog(invoke, request),
    saveBuild: async (name) => savedNames("save_build", { name }),
  };
}

export { createBuildFileCommands };
