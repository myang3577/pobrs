// The IPC commands of the build planner files of `PoE` 2.

import type {
  BuildPlannerCommands,
  BuildPlannerFile,
  BuildPlannerWrite,
} from "../types/build-files";
import {
  expectArray,
  expectRecord,
  expectRecords,
  expectString,
  invalidResponse,
} from "../validate/primitives";
import type { Invoke } from "../ipc-commands";

function parseText(value: unknown, command: string): string {
  if (typeof value !== "string") {
    throw invalidResponse(command, "expected a string");
  }
  return value;
}

function parseFiles(value: unknown, command: string): readonly BuildPlannerFile[] {
  return expectRecords(value, command, "file").map((file) => ({
    display_path: expectString(file, "display_path", command),
    path: expectString(file, "path", command),
  }));
}

function parseWrite(value: unknown, command: string): BuildPlannerWrite {
  const obj = expectRecord(value, command, "response");
  const files = parseFiles(obj["files"], command);
  const kind = expectString(obj, "kind", command);
  if (kind === "existing") {
    return { files, kind };
  }
  if (kind !== "written") {
    throw invalidResponse(command, `unknown kind ${kind}`);
  }
  const errors = expectArray(obj, "errors", command).map((error) => parseText(error, command));
  return { errors, files, kind };
}

function createBuildPlannerCommands(invoke: Invoke): BuildPlannerCommands {
  return {
    buildPlannerDisplayPath: async (path) =>
      parseText(
        await invoke("build_planner_display_file_path", { path }),
        "build_planner_display_file_path",
      ),
    buildPlannerFilePath: async (name, treeSpec, current) =>
      parseText(
        await invoke("build_planner_file_path", { current, name, treeSpec }),
        "build_planner_file_path",
      ),
    exportBuildPlannerFile: async ({ path, text, sets, overwrite }) =>
      parseWrite(
        await invoke("export_build_planner_file", { overwrite, path, sets, text }),
        "export_build_planner_file",
      ),
    exportBuildPlannerLoadouts: async (path, text, overwrite) =>
      parseWrite(
        await invoke("export_build_planner_loadouts", { overwrite, path, text }),
        "export_build_planner_loadouts",
      ),
    openBuildPlannerFolder: async (path) => {
      await invoke("open_build_planner_folder", { path });
    },
  };
}

export { createBuildPlannerCommands };
