// Mock build planner commands. They keep the written paths in memory.

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/require-await */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import type {
  BuildPlannerCommands,
  BuildPlannerFile,
  BuildPlannerNoteCommands,
  BuildPlannerWrite,
} from "../types/build-files";
import type { SharedItemMockContext } from "./mock-shared";

/** Directory of the game in the mock home directory. */
const MOCK_DIR = "/home/exile/Documents/My Games/Path of Exile 2/BuildPlanner/";
const SHORT_DIR = ".../Path of Exile 2/BuildPlanner/";

function directory(path: string): string {
  return path.slice(0, Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\")) + 1);
}

/** Characters that `safe_file_name` of the backend replaces with `-`. */
const UNSAFE_CHARS = String.raw`/\:*?"<>|`;

function isUnsafe(char: string): boolean {
  const code = char.codePointAt(0) ?? 0;
  return code < 32 || code === 127 || UNSAFE_CHARS.includes(char);
}

function safeFileName(name: string): string {
  return Array.from(name || "Unnamed", (char) => {
    if (isUnsafe(char)) {
      return "-";
    }
    return char;
  }).join("");
}

function displayPath(path: string): string {
  if (path.startsWith(MOCK_DIR)) {
    return `${SHORT_DIR}${path.slice(MOCK_DIR.length)}`;
  }
  const parts = path.replace(/\/+$/u, "").split("/");
  return `.../${parts.at(-1) ?? ""}`;
}

function shown(path: string): BuildPlannerFile {
  return { display_path: displayPath(path), path };
}

/** The mock of the note commands. It keeps the notes in memory, by target. */
function createBuildPlannerNoteMocks({
  requireBuild,
  edit,
}: SharedItemMockContext): BuildPlannerNoteCommands {
  const notes = new Map<string, string>();
  return {
    buildPlannerNote: async (target) => {
      requireBuild();
      const note = notes.get(JSON.stringify(target)) ?? "";
      if (target.kind === "slot") {
        return { generated_text: `Generated text of ${target.slot}`, note };
      }
      return { generated_text: null, note };
    },
    setBuildPlannerGeneratedItemText: async (on) =>
      edit((build) => ({ ...build, build_planner: { generated_item_text: on } })),
    setBuildPlannerNote: async (target, note) => {
      requireBuild();
      if (note === "") {
        notes.delete(JSON.stringify(target));
      } else {
        notes.set(JSON.stringify(target), note);
      }
      return edit((build) => ({ ...build }));
    },
  };
}

/** The mock of the commands. `requireBuild` throws when no build is active. */
function createBuildPlannerMocks(requireBuild: () => unknown): BuildPlannerCommands {
  const written = new Set<string>();
  function write(paths: readonly string[], overwrite: boolean): BuildPlannerWrite {
    const existing = paths.filter((path) => written.has(path));
    if (!overwrite && existing.length > 0) {
      return { files: existing.map((path) => shown(path)), kind: "existing" };
    }
    for (const path of paths) {
      written.add(path);
    }
    return { errors: [], files: paths.map((path) => shown(path)), kind: "written" };
  }
  return {
    buildPlannerDisplayPath: async (path) => displayPath(path),
    buildPlannerFilePath: async (name, _treeSpec, current) => {
      let dir = MOCK_DIR;
      if (current !== undefined) {
        dir = directory(current);
      }
      return `${dir}${safeFileName(name)} [0.5].build`;
    },
    exportBuildPlannerFile: async ({ path, overwrite }) => {
      requireBuild();
      return write([path], overwrite);
    },
    exportBuildPlannerLoadouts: async (path, _text, overwrite) => {
      requireBuild();
      return write([path.replace(/ \[\d+\.\d+\]\.build$/u, " - Default [0.5].build")], overwrite);
    },
    openBuildPlannerFolder: async () => {
      requireBuild();
    },
  };
}

export { createBuildPlannerMocks, createBuildPlannerNoteMocks };
