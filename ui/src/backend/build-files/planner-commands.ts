// The IPC commands of the build planner files of `PoE` 2.

import type {
  BuildPlannerCommands,
  BuildPlannerFile,
  BuildPlannerNoteCommands,
  BuildPlannerWrite,
  PlannerNote,
} from "../types/build-files";
import {
  expectArray,
  expectRecord,
  expectRecords,
  expectString,
  invalidResponse,
} from "../validate/primitives";
import type { Invoke } from "../ipc-commands";
import { parseBuildView } from "../validate/build-view";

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

function parseNote(value: unknown, command: string): PlannerNote {
  const obj = expectRecord(value, command, "note");
  const generated = obj["generated_text"];
  if (generated !== null && typeof generated !== "string") {
    throw invalidResponse(command, "expected generated_text to be a string or null");
  }
  return { generated_text: generated, note: expectString(obj, "note", command) };
}

function createBuildPlannerCommands(
  invoke: Invoke,
): BuildPlannerCommands & BuildPlannerNoteCommands {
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
    buildPlannerNote: async (target) =>
      parseNote(await invoke("build_planner_note", { target }), "build_planner_note"),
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
    setBuildPlannerGeneratedItemText: async (on) =>
      parseBuildView(
        await invoke("set_build_planner_generated_item_text", { on }),
        "set_build_planner_generated_item_text",
      ),
    setBuildPlannerNote: async (target, note) =>
      parseBuildView(
        await invoke("set_build_planner_note", { note, target }),
        "set_build_planner_note",
      ),
  };
}

export { createBuildPlannerCommands };
