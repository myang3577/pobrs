// The runner of the edits of the active build: it serializes edits and exports through the
// Mutation queue and reports their errors.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, ExportedBuild, IpcClient } from "../../backend/types";
import { useCallback, useRef } from "react";
import type { BuildSnapshot } from "../use-snapshot";
import type { MutationQueue } from "../mutation-queue";
import { errorMessage } from "../../backend/ipc";
import { useBuildExport } from "./use-build-export";

type EditFn = (action: () => Promise<BuildView>) => Promise<boolean>;
type RunBatchFn = (
  action: (apply: (next: BuildView) => void) => Promise<boolean>,
) => Promise<boolean>;
type EditWithErrorFn = (action: () => Promise<BuildView>) => Promise<string | undefined>;

interface ItemEditRunners {
  readonly edit: EditFn;
  readonly editBatch: RunBatchFn;
  readonly editWithError: EditWithErrorFn;
}

interface BuildEditsContext extends BuildSnapshot {
  readonly client: IpcClient;
  readonly buildSnapshotRef: { readonly current: BuildSnapshot };
  readonly buildGenerationRef?: { readonly current: number } | undefined;
  /** Runs the mutations of the backend one at a time, in call order. */
  readonly queue: MutationQueue;
  readonly setBuild: (build: BuildView) => void;
  readonly setError: (message: string) => void;
  readonly setNotice: (message: string) => void;
}

interface EditRunnerState extends ItemEditRunners {
  readonly exportBuild: () => Promise<ExportedBuild | undefined>;
  readonly exportBuildQuietly: () => Promise<boolean>;
  readonly exported: ExportedBuild | undefined;
}

/** Serializes build edits and exports through the mutation queue and reports errors. */
function useEditRunner(context: BuildEditsContext): EditRunnerState {
  const { buildGenerationRef, queue, setBuild, setError, setNotice } = context;
  const { exportBuildQuietly, exported, requestExport } = useBuildExport(context);
  const failuresRef = useRef<string[]>([]);
  const applyBuild = useCallback(
    (next: BuildView) => {
      setBuild(next);
      setNotice("");
    },
    [setBuild, setNotice],
  );

  const run = useCallback(
    async <TResult>(action: () => Promise<TResult>): Promise<TResult | undefined> => {
      failuresRef.current = [];
      setError("");
      try {
        return await action();
      } catch (error) {
        failuresRef.current.push(errorMessage(error));
        setNotice("");
        setError(failuresRef.current.join("\n"));
        return undefined;
      }
    },
    [setError, setNotice],
  );

  const edit = useCallback(
    async (action: () => Promise<BuildView>): Promise<boolean> =>
      (await run(async () =>
        queue.enqueue(async () => {
          applyBuild(await action());
          return true;
        }),
      )) === true,
    [applyBuild, queue, run],
  );

  const editBatch = useCallback(
    async (action: (apply: (next: BuildView) => void) => Promise<boolean>): Promise<boolean> => {
      const expectedGen = buildGenerationRef?.current;
      return (
        (await run(async () =>
          queue.enqueue(async () => {
            if (buildGenerationRef !== undefined && buildGenerationRef.current !== expectedGen) {
              return false;
            }
            return action(applyBuild);
          }),
        )) === true
      );
    },
    [applyBuild, buildGenerationRef, queue, run],
  );

  const exportBuild = useCallback(
    async (): Promise<ExportedBuild | undefined> =>
      run(async () => {
        const result = await requestExport();
        setNotice("Exported the active build.");
        return result;
      }),
    [requestExport, run, setNotice],
  );

  const editWithError = useCallback(
    async (action: () => Promise<BuildView>): Promise<string | undefined> => {
      try {
        await queue.enqueue(async () => {
          applyBuild(await action());
          setError("");
        });
        return undefined;
      } catch (error) {
        return errorMessage(error);
      }
    },
    [applyBuild, queue, setError],
  );

  return { edit, editBatch, editWithError, exportBuild, exportBuildQuietly, exported };
}

export { useEditRunner };
export type { BuildEditsContext, ItemEditRunners };
