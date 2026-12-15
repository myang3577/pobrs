// Payloads and commands of the build planner files of `PoE` 2 (`.build`) and their notes.

import type { BuildView } from "../index";

/** The texts of a build planner file. */
interface BuildPlannerText {
  readonly name: string;
  readonly author: string;
  readonly description: string;
  /** Whether an item slot without a note gets the name and the modifiers of its item. */
  readonly generated_item_text: boolean;
}

/** The sets of a build planner file. */
interface BuildPlannerSets {
  /** 1-based position of the passive tree spec. */
  readonly tree_spec: number;
  readonly skill_set: number;
  readonly item_set: number;
}

/** An export of the selected sets. Without `overwrite`, an existing file stops it. */
interface BuildPlannerExport {
  readonly path: string;
  readonly text: BuildPlannerText;
  readonly sets: BuildPlannerSets;
  readonly overwrite: boolean;
}

/** A written file. */
interface BuildPlannerFile {
  readonly path: string;
  /** The path with the directory of the game shortened. */
  readonly display_path: string;
}

/** Result of an export: the files that exist, which it did not overwrite, or the written files. */
type BuildPlannerWrite =
  | { readonly kind: "existing"; readonly files: readonly BuildPlannerFile[] }
  | {
      readonly kind: "written";
      readonly files: readonly BuildPlannerFile[];
      readonly errors: readonly string[];
    };

/** The commands of the build planner files. */
interface BuildPlannerCommands {
  /**
   * The file path of the build `name` with the tree version of a tree spec: in the directory of
   * `current`, or in the directory of the game.
   */
  buildPlannerFilePath: (name: string, treeSpec: number, current?: string) => Promise<string>;
  /** The path with the directory of the game shortened. */
  buildPlannerDisplayPath: (path: string) => Promise<string>;
  /** Writes the file of the sets. */
  exportBuildPlannerFile: (request: BuildPlannerExport) => Promise<BuildPlannerWrite>;
  /** Writes the file of each loadout next to `path`. */
  exportBuildPlannerLoadouts: (
    path: string,
    text: BuildPlannerText,
    overwrite: boolean,
  ) => Promise<BuildPlannerWrite>;
  /** Opens the directory of the path in the file manager. */
  openBuildPlannerFolder: (path: string) => Promise<void>;
}

/** What a note of the build planner belongs to. */
type PlannerNoteTarget =
  | { readonly kind: "gem"; readonly group_index: number; readonly gem_index: number }
  | { readonly kind: "slot"; readonly slot: string };

/** A note of the build planner, as its editor shows it. */
interface PlannerNote {
  /** Text of the note. Empty when there is none. */
  readonly note: string;
  /** Generated text of the item in a slot, which the editor can insert. */
  readonly generated_text: string | null;
}

/**
 * The notes of gems and item slots, and the setting of generated item text, that the build keeps
 * for its build planner files.
 */
interface BuildPlannerNoteCommands {
  buildPlannerNote: (target: PlannerNoteTarget) => Promise<PlannerNote>;
  /** Sets the note of the target. An empty note removes it. */
  setBuildPlannerNote: (target: PlannerNoteTarget, note: string) => Promise<BuildView>;
  /** Sets whether an item slot without a note gets generated item text. */
  setBuildPlannerGeneratedItemText: (on: boolean) => Promise<BuildView>;
}

export type {
  BuildPlannerCommands,
  BuildPlannerFile,
  BuildPlannerNoteCommands,
  BuildPlannerSets,
  BuildPlannerText,
  BuildPlannerWrite,
  PlannerNote,
  PlannerNoteTarget,
};
