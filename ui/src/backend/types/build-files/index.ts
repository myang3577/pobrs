// Payloads and commands of saved builds, build files, and links to build sites.

import type { BuildInputKind, BuildLink } from "./links";
import type { BuildPlannerCommands, BuildPlannerNoteCommands } from "./planner";
import type { BuildView, Game, StatMap } from "../index";
import type { CalcMode } from "../calcs";
import type { SavedTimelessFinder } from "../timeless";
import type { SharedItemSetCommands } from "../../build-files/item-sets/types";

/** The active build as PoB XML and as a share code. */
interface ExportedBuild {
  readonly xml: string;
  readonly share_code: string;
}

/** Result of `import_build`. */
interface BuildImportSummary {
  readonly game: Game;
  readonly class_name: string | null;
  readonly ascend_class_name: string | null;
  readonly level: number;
  readonly evaluated: boolean;
  readonly stats: StatMap;
  readonly warnings: readonly string[];
}

/** Request for a native OS directory or XML file picker dialog. */
interface PickRequest {
  readonly kind: "directory" | "open-xml" | "save-xml";
  readonly title: string;
}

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
  /** Tells what the text of an import box is. Downloads nothing. */
  checkBuildInput: (input: string) => Promise<BuildInputKind>;
  /** Downloads the build code of a build site link. Changes nothing. */
  downloadBuildLink: (input: string) => Promise<string>;
  /** Takes the `pob:` and `pob2:` links that opened the app since the last call. */
  takeOpenedLinks: () => Promise<readonly string[]>;
  /** Opens a poe.ninja page in the browser of the system. Other URLs are an error. */
  openExternalUrl: (url: string) => Promise<void>;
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
  /** Opens a native OS picker dialog. Returns `undefined` when the user cancels. */
  pickPath: (request: PickRequest) => Promise<string | undefined>;
  /** Imports a build from an XML or share-code file on disk. */
  importBuildFile: (path: string) => Promise<BuildImportSummary>;
  /** Writes the active build XML to a file on disk without marking it as a saved build. */
  exportBuildFile: (path: string) => Promise<void>;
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
  /** Whether `View Skill Details` (`SkillSelect` / `ViewSkillDetails`) is collapsed. */
  readonly skill_select_collapsed?: boolean | undefined;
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
  BuildFileCommands,
  BuildImportSummary,
  ExportedBuild,
  PickRequest,
  SavedBuildEntry,
  SavedBuildList,
  SavedKind,
  SavedTreeView,
  SavedViewState,
  SharedItem,
  SharedItemCommands,
  ViewStateChange,
  ViewStateChanged,
  ViewStateCommands,
};
export type { BuildInputKind, BuildLink, ImportBuild, ImportTarget } from "./links";
export type {
  BuildPlannerCommands,
  BuildPlannerFile,
  BuildPlannerNoteCommands,
  BuildPlannerSets,
  BuildPlannerText,
  BuildPlannerWrite,
  PlannerNote,
  PlannerNoteTarget,
} from "./planner";
