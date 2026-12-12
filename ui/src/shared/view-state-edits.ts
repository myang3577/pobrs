import type { BuildView, IpcClient, ViewStateChange } from "../backend/types";
import type { MutationQueue } from "../state/mutation-queue";
import { errorMessage } from "../backend/ipc";
import { useMemo } from "react";
import { withViewChange } from "../backend/build-files/view-state";

/** Changes of the view state that a save writes. */
interface ViewStateEdits {
  /**
   * Changes the view state. It is not an undo step. A change of the tree search or of the Calcs
   * skill makes the build unsaved while it differs from the saved build.
   */
  readonly handleSetViewState: (change: ViewStateChange) => Promise<boolean>;
}

interface ViewStateContext {
  readonly setViewState: IpcClient["setViewState"];
  /** Runs the mutations of the backend one at a time, in call order. */
  readonly queue: MutationQueue;
  readonly buildGenerationRef: { readonly current: number };
  /** Changes the build without a new revision. */
  readonly patchBuild: (patch: (build: BuildView) => BuildView) => void;
  readonly setError: (message: string) => void;
}

/**
 * The edits of the view state. They run in the order of the edits of the build, and a change for
 * a build that a load replaced first does not go to the new build. The build keeps the change, so
 * that a tab that opens again shows it.
 */
function useViewStateEdits(context: ViewStateContext): ViewStateEdits {
  const { setViewState, queue, buildGenerationRef, patchBuild, setError } = context;
  return useMemo(
    () => ({
      handleSetViewState: async (change: ViewStateChange): Promise<boolean> => {
        const generation = buildGenerationRef.current;
        try {
          return await queue.enqueue(async () => {
            if (buildGenerationRef.current !== generation) {
              return false;
            }
            const { is_dirty } = await setViewState(change);
            patchBuild((build) => ({ ...withViewChange(build, change), is_dirty }));
            return true;
          });
        } catch (error) {
          setError(errorMessage(error));
          return false;
        }
      },
    }),
    [buildGenerationRef, patchBuild, queue, setError, setViewState],
  );
}

export { useViewStateEdits };
export type { ViewStateEdits };
