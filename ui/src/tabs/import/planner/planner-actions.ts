// The export actions of the build planner section and their messages (upstream `ImportTab.lua`).

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BuildPlannerCommands,
  BuildPlannerFile,
  BuildPlannerSets,
  BuildPlannerText,
  BuildPlannerWrite,
} from "../../../backend/types/build-files";
import { errorMessage } from "../../../backend/ipc";

/** A popup of upstream about the last action, and the export that an `Overwrite` button runs. */
interface PlannerMessage {
  readonly title: string;
  readonly text: string;
  readonly isError: boolean;
  readonly overwrite?: () => Promise<void>;
}

interface PlannerActionInputs {
  readonly commands: BuildPlannerCommands;
  readonly path: string;
  readonly displayPath: string;
  readonly text: BuildPlannerText;
  readonly sets: BuildPlannerSets;
  /** Whether messages show full paths. */
  readonly showFullPath: boolean;
  readonly setMessage: (message: PlannerMessage) => void;
}

interface PlannerActions {
  readonly exportSelected: (overwrite: boolean) => Promise<void>;
  readonly exportLoadouts: (overwrite: boolean) => Promise<void>;
  readonly openFolder: () => Promise<void>;
}

function fileName(path: string): string {
  return path.split(/[/\\]/u).at(-1) ?? path;
}

function directory(path: string): string {
  const at = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  if (at < 0) {
    return ".";
  }
  return path.slice(0, at + 1);
}

function writtenText(
  result: Extract<BuildPlannerWrite, { readonly kind: "written" }>,
  shown: (file: BuildPlannerFile) => string,
): string {
  const files = result.files.map((file) => shown(file)).join("\n");
  const text = `Wrote ${result.files.length} file(s):\n${files}`;
  if (result.errors.length === 0) {
    return text;
  }
  return `${text}\n\n${result.errors.length} failed:\n${result.errors.join("\n")}`;
}

function plannerActions(inputs: PlannerActionInputs): PlannerActions {
  const { commands, path, text, sets, setMessage } = inputs;
  function shown(file: BuildPlannerFile): string {
    if (inputs.showFullPath) {
      return file.path;
    }
    return file.display_path;
  }
  const target = shown({ display_path: inputs.displayPath, path });

  async function exportSelected(overwrite: boolean): Promise<void> {
    try {
      const result = await commands.exportBuildPlannerFile({ overwrite, path, sets, text });
      if (result.kind === "existing") {
        setMessage({
          isError: false,
          overwrite: async () => exportSelected(true),
          text: `A file already exists at:\n${target}\n\nOverwrite it?`,
          title: "Overwrite?",
        });
        return;
      }
      setMessage({
        isError: false,
        text: `Build file exported successfully to:\n${target}`,
        title: "Success",
      });
    } catch (error) {
      setMessage({
        isError: true,
        text: `Couldn't save the build file to:\n${target}\n\n${errorMessage(error)}\nMake sure the save folder exists and is writable.`,
        title: "Error",
      });
    }
  }

  async function exportLoadouts(overwrite: boolean): Promise<void> {
    try {
      const result = await commands.exportBuildPlannerLoadouts(path, text, overwrite);
      if (result.kind === "existing") {
        const names = result.files.map((file) => fileName(file.path)).join("\n");
        setMessage({
          isError: false,
          overwrite: async () => exportLoadouts(true),
          text: `${result.files.length} file(s) already exist:\n${names}\n\nOverwrite them?`,
          title: "Overwrite?",
        });
        return;
      }
      setMessage({
        isError: result.errors.length > 0,
        text: writtenText(result, shown),
        title: "Loadout export",
      });
    } catch (error) {
      setMessage({ isError: true, text: errorMessage(error), title: "Loadout export" });
    }
  }

  async function openFolder(): Promise<void> {
    try {
      await commands.openBuildPlannerFolder(path);
    } catch (error) {
      const dir = shown({ display_path: directory(inputs.displayPath), path: directory(path) });
      setMessage({
        isError: true,
        text: `Couldn't open the folder:\n${dir}\n\n${errorMessage(error)}`,
        title: "Error",
      });
    }
  }

  return { exportLoadouts, exportSelected, openFolder };
}

export { plannerActions };
export type { PlannerMessage };
