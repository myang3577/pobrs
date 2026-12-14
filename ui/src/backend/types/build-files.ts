// Payloads and commands of saved builds, build files, and links to build sites.

import type { BuildImportSummary, BuildView, Game, PickRequest } from "./index";
import type { BuildDiff } from "./compare";
import type { CalcMode } from "./calcs";
import type { SavedTimelessFinder } from "./timeless";
import type { SharedItemSetCommands } from "../build-files/item-sets/types";

/** A link to a build on a build site. */
interface BuildLink {
  /** Name of the build site. */
  readonly site: string;
  /** Address that the app downloads. */
  readonly url: string;
  /** The link of the build page, which a save writes as `importLink`. */
  readonly link: string;
}

/** Where an import goes: the active build, which keeps its saved file, or a new build. */
type ImportTarget = "active" | "new";

/**
 * Imports a share code or XML to `target`. `importLink` is the build site link that it came from,
 * absent for a code or XML that the user pasted.
 */
type ImportBuild = (
  input: string,
  target: ImportTarget,
  importLink?: string,
) => Promise<BuildImportSummary>;

/** The kind of an entry in the saved build list. */
type SavedKind = "build" | "folder";

/** A saved build in the list. */
interface SavedBuildEntry {
  /** Path of the build, for example `Leveling/My build`. */
  readonly path: string;
  /** `null` when the file is not a build. */
  readonly game: Game | null;
  readonly level: number | null;
  readonly class_name: string | null;
  readonly ascend_class_name: string | null;
  /** Time of the last change, in milliseconds after 1970. */
  readonly modified: number | null;
}

/** A folder of saved builds in the list. */
interface SavedFolderEntry {
  /** Path of the folder, for example `Leveling/Acts`. */
  readonly path: string;
  readonly modified: number | null;
}

/** All saved builds and folders. */
interface SavedBuildList {
  readonly builds: readonly SavedBuildEntry[];
  readonly folders: readonly SavedFolderEntry[];
}

/** An item that all builds of a game share. */
interface SharedItem {
  readonly id: number;
  /** Item name of upstream `Item.lua`. */
  readonly name: string;
  readonly raw: string;
}

/** The commands of the items that all builds of the active game share. */
interface SharedItemCommands {
  listSharedItems: () => Promise<readonly SharedItem[]>;
  /** Adds a copy of an item of the build to the shared items. Returns the shared items. */
  shareItem: (itemId: number) => Promise<readonly SharedItem[]>;
  /** Adds an item from raw text to the shared items. Returns the shared items. */
  shareItemText: (rawText: string) => Promise<readonly SharedItem[]>;
  /** Adds a copy of a shared item to the item pool of the build. */
  addSharedItem: (id: number) => Promise<BuildView>;
  /** Removes a shared item. Returns the shared items. */
  deleteSharedItem: (id: number) => Promise<readonly SharedItem[]>;
}

/** The commands of saved builds, build files, and links to build sites. */
interface BuildFileCommands
  extends
    SharedItemCommands,
    SharedItemSetCommands,
    BuildPlannerCommands,
    BuildPlannerNoteCommands {
  /** Quits the desktop app. It asks first when the build has unsaved changes. */
  closeApp: () => Promise<void>;
  /** The build site link in pasted text. `undefined` when it is not a link. Downloads nothing. */
  findBuildLink: (input: string) => Promise<BuildLink | undefined>;
  /** Downloads the build code of a build site link. Changes nothing. */
  downloadBuildLink: (input: string) => Promise<string>;
  /** Takes the `pob:` and `pob2:` links that opened the app since the last call. */
  takeOpenedLinks: () => Promise<readonly string[]>;
  listSavedBuilds: () => Promise<SavedBuildList>;
  /** Saves the active build at the path. Returns the list, like all commands that change it. */
  saveBuild: (name: string) => Promise<SavedBuildList>;
  createSavedFolder: (path: string) => Promise<SavedBuildList>;
  /** Renames or moves a saved build or folder. */
  renameSaved: (kind: SavedKind, from: string, to: string) => Promise<SavedBuildList>;
  copySaved: (kind: SavedKind, from: string, to: string) => Promise<SavedBuildList>;
  /** Deletes a saved build, or a folder with all its builds. */
  deleteSaved: (kind: SavedKind, path: string) => Promise<SavedBuildList>;
  /** Makes a saved build the active build. It clears the undo history. */
  loadSavedBuild: (name: string) => Promise<BuildView>;
  /** Evaluates a saved build for comparison without modifying the active build or history. */
  evaluateSavedBuild: (name: string) => Promise<BuildView>;
  /** Structural diff from the active build to a saved build. Changes nothing. */
  compareSavedBuild: (name: string) => Promise<BuildDiff>;
  /** Opens a native OS picker dialog. Returns `undefined` when the user cancels. */
  pickPath: (request: PickRequest) => Promise<string | undefined>;
  /** Imports a build from an XML or share-code file on disk. */
  importBuildFile: (path: string) => Promise<BuildImportSummary>;
  /** Writes the active build XML to a file on disk without marking it as a saved build. */
  exportBuildFile: (path: string) => Promise<void>;
}

// The build planner files of `PoE` 2 (`.build`).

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

/** The view of the passive tree that a save writes (`<TreeView>`). */
interface SavedTreeView {
  /** Zoom step of upstream: the zoom is `1.2 ** zoom_level`. */
  readonly zoom_level: number;
  /** Offset of the tree center from the view center, in pixels. */
  readonly zoom_x: number;
  readonly zoom_y: number;
  /** Text of the search box. */
  readonly search: string;
  /** Whether node previews show the stat differences. Ctrl+D toggles it on the Tree tab. */
  readonly show_stat_differences: boolean;
}

/** The skill and the options of the Calcs tab that a save writes (`<Calcs>`). */
interface SavedCalcsSkill {
  /** 1-based skill group. */
  readonly skill_number: number;
  readonly buff_mode: CalcMode;
  readonly show_minion: boolean;
}

/**
 * The view state of a build that a save writes. A change is not an undo step. A change of the tree
 * search, of the Calcs skill, or of most finder options makes the build unsaved, while it differs
 * from the saved build.
 */
interface SavedViewState {
  readonly tree_view: SavedTreeView;
  /** Whether item previews show the stat differences. Ctrl+D toggles it on the Items tab. */
  readonly show_item_stat_differences: boolean;
  readonly calcs: SavedCalcsSkill;
  readonly timeless: SavedTimelessFinder;
}

/** A change of the view state of the build. */
type ViewStateChange =
  | {
      readonly kind: "tree_camera";
      readonly zoom_level: number;
      readonly zoom_x: number;
      readonly zoom_y: number;
    }
  | { readonly kind: "tree_search"; readonly search: string }
  | { readonly kind: "tree_stat_differences"; readonly show: boolean }
  | { readonly kind: "item_stat_differences"; readonly show: boolean }
  | ({ readonly kind: "calcs_skill" } & SavedCalcsSkill)
  | ({ readonly kind: "timeless_finder" } & SavedTimelessFinder)
  | {
      readonly kind: "calcs_section";
      /** Section ID, such as `HitDamage`. */
      readonly id: string;
      /** Sub-section ID: the label without the characters that are not letters or digits. */
      readonly subsection: string;
      readonly collapsed: boolean;
    };

/** The state of the active build after a change of its view state. */
interface ViewStateChanged {
  /** Whether the build differs from its saved file. */
  readonly is_dirty: boolean;
}

interface ViewStateCommands {
  /** Changes the view state of the active build. Undo skips it. */
  setViewState: (change: ViewStateChange) => Promise<ViewStateChanged>;
}

export type {
  SavedTreeView,
  SavedViewState,
  ViewStateChange,
  ViewStateChanged,
  ViewStateCommands,
  BuildFileCommands,
  BuildPlannerCommands,
  BuildPlannerNoteCommands,
  PlannerNote,
  PlannerNoteTarget,
  BuildPlannerFile,
  BuildPlannerSets,
  BuildPlannerText,
  BuildPlannerWrite,
  BuildLink,
  ImportBuild,
  ImportTarget,
  SavedBuildEntry,
  SavedBuildList,
  SavedKind,
  SharedItem,
  SharedItemCommands,
};
