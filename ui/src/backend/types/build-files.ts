// Payloads and commands of saved builds, build files, and links to build sites.

import type { BuildImportSummary, BuildView, PickRequest } from "./index";
import type { BuildDiff } from "./compare";

/** A link to a build on a build site. */
interface BuildLink {
  /** Name of the build site. */
  readonly site: string;
  /** Address that the app downloads. */
  readonly url: string;
}

/** The commands of saved builds, build files, and links to build sites. */
interface BuildFileCommands {
  /** The build site link in pasted text. `undefined` when it is not a link. Downloads nothing. */
  findBuildLink: (input: string) => Promise<BuildLink | undefined>;
  /** Downloads the build code of a build site link. Changes nothing. */
  downloadBuildLink: (input: string) => Promise<string>;
  /** Names of the saved builds in alphabetical order. */
  listSavedBuilds: () => Promise<readonly string[]>;
  /** Saves the active build under the name. Returns the names of all saved builds. */
  saveBuild: (name: string) => Promise<readonly string[]>;
  /** Makes a saved build the active build. It clears the undo history. */
  loadSavedBuild: (name: string) => Promise<BuildView>;
  /** Evaluates a saved build for comparison without modifying the active build or history. */
  evaluateSavedBuild: (name: string) => Promise<BuildView>;
  /** Structural diff from the active build to a saved build. Changes nothing. */
  compareSavedBuild: (name: string) => Promise<BuildDiff>;
  /** Deletes a saved build. Returns the names of the remaining saved builds. */
  deleteSavedBuild: (name: string) => Promise<readonly string[]>;
  /** Opens a native OS picker dialog. Returns `undefined` when the user cancels. */
  pickPath: (request: PickRequest) => Promise<string | undefined>;
  /** Imports a build from an XML or share-code file on disk. */
  importBuildFile: (path: string) => Promise<BuildImportSummary>;
  /** Writes the active build XML to a file on disk without marking it as a saved build. */
  exportBuildFile: (path: string) => Promise<void>;
}

export type { BuildFileCommands, BuildLink };
