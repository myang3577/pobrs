// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Action, Banners } from "../use-banners";
import type {
  BuildDiff,
  BuildView,
  IpcClient,
  SavedBuildList,
  SavedKind,
} from "../../backend/types";
import { useMemo, useState } from "react";
import { movePresets } from "../../header/modals/loadout/move-presets";

/** The builds saved on this computer. The path of a build is, for example, `Folder/My build`. */
interface SavedBuilds {
  /** Increments after a change so pickers refresh their saved-build list. */
  readonly version: number;
  readonly list: () => Promise<SavedBuildList>;
  /** Saves the active build and refreshes the view. Resolves to the list of saved builds. */
  readonly save: (path: string) => Promise<SavedBuildList>;
  /**
   * Like `save`, but a failure sets the workbench error banner instead of rejecting. Resolves to
   * whether the build was saved.
   */
  readonly saveWithBanner: (path: string) => Promise<boolean>;
  readonly createFolder: (path: string) => Promise<SavedBuildList>;
  /** Renames or moves a saved build or folder. */
  readonly rename: (kind: SavedKind, from: string, to: string) => Promise<SavedBuildList>;
  readonly copy: (kind: SavedKind, from: string, to: string) => Promise<SavedBuildList>;
  readonly remove: (kind: SavedKind, path: string) => Promise<SavedBuildList>;
  /** Makes a saved build the active build. Rejects with the error when it fails. */
  readonly load: (name: string) => Promise<void>;
  /** Like `load`, but a failure sets the workbench error banner instead of rejecting. */
  readonly loadWithBanner: (name: string) => Promise<void>;
  /** Evaluates a saved build for comparison without modifying the active build. */
  readonly evaluate: (name: string) => Promise<BuildView>;
  /** Structural diff from the active build to a saved build. Changes nothing. */
  readonly compare: (name: string) => Promise<BuildDiff>;
}

function loadAction(client: IpcClient, name: string): Action {
  return async () => {
    const view = await client.loadSavedBuild(name);
    return {
      build: view,
      notice: `Loaded saved build "${name}".`,
      replacesBuild: true,
      treeGame: view.game,
    };
  };
}

/** The actions on the builds saved on this computer. */
function useSavedBuilds(
  client: IpcClient,
  banners: Pick<Banners, "run" | "runOrThrow">,
): SavedBuilds {
  const { run, runOrThrow } = banners;
  const [version, setVersion] = useState(0);
  return useMemo(() => {
    /** Changes the list, then refreshes the view: the active build follows its saved build. */
    async function change(
      action: () => Promise<SavedBuildList>,
      notice: string,
    ): Promise<SavedBuildList> {
      let next: SavedBuildList = { builds: [], folders: [] };
      await runOrThrow(async () => {
        next = await action();
        return { notice };
      });
      setVersion((prev) => prev + 1);
      return next;
    }
    return {
      compare: async (name) => client.compareSavedBuild(name),
      copy: async (kind, from, to) =>
        change(async () => client.copySaved(kind, from, to), `Copied "${from}" to "${to}".`),
      createFolder: async (path) =>
        change(async () => client.createSavedFolder(path), `Created folder "${path}".`),
      evaluate: async (name) => client.evaluateSavedBuild(name),
      list: async () => client.listSavedBuilds(),
      load: async (name) => runOrThrow(loadAction(client, name)),
      loadWithBanner: async (name) => run(loadAction(client, name)),
      remove: async (kind, path) =>
        change(async () => client.deleteSaved(kind, path), `Deleted "${path}".`),
      rename: async (kind, from, to) => {
        const renamed = await change(
          async () => client.renameSaved(kind, from, to),
          `Renamed "${from}" to "${to}".`,
        );
        movePresets(kind, from, to);
        return renamed;
      },
      save: async (path) => change(async () => client.saveBuild(path), `Saved build "${path}".`),
      saveWithBanner: async (path) => {
        let saved = false;
        await run(async () => {
          await client.saveBuild(path);
          saved = true;
          setVersion((prev) => prev + 1);
          return { notice: `Saved build "${path}".` };
        });
        return saved;
      },
      version,
    };
  }, [client, run, runOrThrow, version]);
}

export { useSavedBuilds };
export type { SavedBuilds };
