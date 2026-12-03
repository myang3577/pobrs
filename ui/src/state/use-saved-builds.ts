// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Action } from "./use-banners";
import type { IpcClient } from "../backend/types";
import type { MutationQueue } from "./mutation-queue";
import { useMemo } from "react";

/** The builds saved on this computer. */
interface SavedBuilds {
  readonly list: () => Promise<readonly string[]>;
  /** Saves the active build. Resolves to the names of all saved builds. */
  readonly save: (name: string) => Promise<readonly string[]>;
  /** Resolves to the names of the remaining saved builds. */
  readonly remove: (name: string) => Promise<readonly string[]>;
  /** Makes a saved build the active build. Rejects with the error when it fails. */
  readonly load: (name: string) => Promise<void>;
}

/** The actions on the builds saved on this computer. */
function useSavedBuilds(
  client: IpcClient,
  queue: MutationQueue,
  runOrThrow: (action: Action) => Promise<void>,
): SavedBuilds {
  return useMemo(
    () => ({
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
      remove: async (name) => queue.enqueue(async () => client.deleteSavedBuild(name)),
      save: async (name) => queue.enqueue(async () => client.saveBuild(name)),
    }),
    [client, queue, runOrThrow],
  );
}

export { useSavedBuilds };
export type { SavedBuilds };
