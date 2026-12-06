// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, IpcClient } from "../backend/types";
import { useMemo, useState } from "react";
import type { Action } from "./use-banners";
import type { MutationQueue } from "./mutation-queue";

/** The builds saved on this computer. */
interface SavedBuilds {
  /** Increments after save or remove so pickers refresh their saved-build list. */
  readonly version: number;
  readonly list: () => Promise<readonly string[]>;
  /** Saves the active build and refreshes the view. Resolves to the names of all saved builds. */
  readonly save: (name: string) => Promise<readonly string[]>;
  /** Resolves to the names of the remaining saved builds. */
  readonly remove: (name: string) => Promise<readonly string[]>;
  /** Makes a saved build the active build. Rejects with the error when it fails. */
  readonly load: (name: string) => Promise<void>;
  /** Evaluates a saved build for comparison without modifying the active build. */
  readonly evaluate: (name: string) => Promise<BuildView>;
}

/** The actions on the builds saved on this computer. */
function useSavedBuilds(
  client: IpcClient,
  queue: MutationQueue,
  runOrThrow: (action: Action) => Promise<void>,
): SavedBuilds {
  const [version, setVersion] = useState(0);
  return useMemo(
    () => ({
      evaluate: async (name) => client.evaluateSavedBuild(name),
      list: async () => client.listSavedBuilds(),
      load: async (name) =>
        runOrThrow(async () => {
          const view = await client.loadSavedBuild(name);
          return {
            build: view,
            notice: `Loaded saved build "${name}".`,
            replacesBuild: true,
            treeGame: view.game,
          };
        }),
      remove: async (name) => {
        const names = await queue.enqueue(async () => client.deleteSavedBuild(name));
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
      version,
    }),
    [client, queue, runOrThrow, version],
  );
}

export { useSavedBuilds };
export type { SavedBuilds };
