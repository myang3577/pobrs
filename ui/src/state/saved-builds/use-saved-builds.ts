// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Action, Banners } from "../use-banners";
import type { BuildDiff, BuildView, IpcClient } from "../../backend/types";
import { useMemo, useState } from "react";

/** The builds saved on this computer. */
interface SavedBuilds {
  /** Increments after save or remove so pickers refresh their saved-build list. */
  readonly version: number;
  readonly list: () => Promise<readonly string[]>;
  /** Saves the active build and refreshes the view. Resolves to the names of all saved builds. */
  readonly save: (name: string) => Promise<readonly string[]>;
  /**
   * Like `save`, but a failure sets the workbench error banner instead of rejecting. Resolves to
   * whether the build was saved.
   */
  readonly saveWithBanner: (name: string) => Promise<boolean>;
  /** Resolves to the names of the remaining saved builds. */
  readonly remove: (name: string) => Promise<readonly string[]>;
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
  return useMemo(
    () => ({
      compare: async (name) => client.compareSavedBuild(name),
      evaluate: async (name) => client.evaluateSavedBuild(name),
      list: async () => client.listSavedBuilds(),
      load: async (name) => runOrThrow(loadAction(client, name)),
      loadWithBanner: async (name) => run(loadAction(client, name)),
      remove: async (name) => {
        let names: readonly string[] = [];
        // Deleting the active saved build makes it unsaved, so the build view refreshes too.
        await runOrThrow(async () => {
          names = await client.deleteSavedBuild(name);
          return { notice: `Deleted saved build "${name}".` };
        });
        setVersion((prev) => prev + 1);
        return names;
      },
      save: async (name) => {
        let names: readonly string[] = [];
        await runOrThrow(async () => {
          names = await client.saveBuild(name);
          return { notice: `Saved build "${name}".` };
        });
        setVersion((prev) => prev + 1);
        return names;
      },
      saveWithBanner: async (name) => {
        let saved = false;
        await run(async () => {
          await client.saveBuild(name);
          saved = true;
          setVersion((prev) => prev + 1);
          return { notice: `Saved build "${name}".` };
        });
        return saved;
      },
      version,
    }),
    [client, run, runOrThrow, version],
  );
}

export { useSavedBuilds };
export type { SavedBuilds };
