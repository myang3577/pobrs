// Payloads and commands of saved builds, build files, and links to build sites.

import type { BuildImportSummary, BuildView, Game, PickRequest } from "./index";
import type { BuildDiff } from "./compare";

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
  readonly title: string;
  readonly raw: string;
}

/** The commands of the items that all builds of the active game share. */
interface SharedItemCommands {
  listSharedItems: () => Promise<readonly SharedItem[]>;
  /** Adds a copy of an item of the build to the shared items. Returns the shared items. */
  shareItem: (itemId: number) => Promise<readonly SharedItem[]>;
  /** Adds a copy of a shared item to the item pool of the build. */
  addSharedItem: (id: number) => Promise<BuildView>;
  /** Removes a shared item. Returns the shared items. */
  deleteSharedItem: (id: number) => Promise<readonly SharedItem[]>;
}

/** The commands of saved builds, build files, and links to build sites. */
interface BuildFileCommands extends SharedItemCommands {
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
  /** Evaluates an imported share code or XML for comparison. Changes nothing. */
  evaluateBuildInput: (input: string) => Promise<BuildView>;
  /** Structural diff from the active build to a saved build. Changes nothing. */
  compareSavedBuild: (name: string) => Promise<BuildDiff>;
  /** Opens a native OS picker dialog. Returns `undefined` when the user cancels. */
  pickPath: (request: PickRequest) => Promise<string | undefined>;
  /** Imports a build from an XML or share-code file on disk. */
  importBuildFile: (path: string) => Promise<BuildImportSummary>;
  /** Writes the active build XML to a file on disk without marking it as a saved build. */
  exportBuildFile: (path: string) => Promise<void>;
}

export type {
  BuildFileCommands,
  BuildLink,
  ImportBuild,
  ImportTarget,
  SavedBuildEntry,
  SavedBuildList,
  SavedKind,
  SharedItem,
  SharedItemCommands,
};
