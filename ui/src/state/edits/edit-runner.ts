// The runner of the edits of the active build: it serializes edits and exports through the
// Mutation queue and reports their errors.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, ExportedBuild, IpcClient } from "../../backend/types";
import { useCallback, useEffect, useRef, useState } from "react";
import type { MutationQueue } from "../mutation-queue";
import { errorMessage } from "../../backend/ipc";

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

interface ExportEntry {
  /** The build that was exported. A later build object means the export is stale. */
  readonly build: BuildView | undefined;
  readonly exported: ExportedBuild;
}

/** The export of `build`. `undefined` when the build changed since the export. */
function currentExport(
  entry: ExportEntry | undefined,
  build: BuildView | undefined,
): ExportedBuild | undefined {
  if (entry?.build === build) {
    return entry?.exported;
  }
  return undefined;
}

/** Tracks the latest committed build and applies updates while clearing the notice banner. */
function useApplyBuild(
  build: BuildView | undefined,
  setBuild: (build: BuildView) => void,
  setNotice: (message: string) => void,
): {
  readonly applyBuild: (next: BuildView) => void;
  readonly latestBuildRef: { readonly current: BuildView | undefined };
} {
  const latestBuildRef = useRef(build);
  useEffect(() => {
    latestBuildRef.current = build;
  }, [build]);
  const applyBuild = useCallback(
    (next: BuildView) => {
      latestBuildRef.current = next;
      setBuild(next);
      setNotice("");
    },
    [setBuild, setNotice],
  );
  return { applyBuild, latestBuildRef };
}

interface BuildEditsContext {
  readonly client: IpcClient;
  readonly build: BuildView | undefined;
  readonly buildGenerationRef?: { readonly current: number } | undefined;
  /** Runs the mutations of the backend one at a time, in call order. */
  readonly queue: MutationQueue;
  readonly setBuild: (build: BuildView) => void;
  readonly setError: (message: string) => void;
  readonly setNotice: (message: string) => void;
}

interface EditRunnerState extends ItemEditRunners {
  readonly exportBuild: () => Promise<ExportedBuild | undefined>;
  readonly exported: ExportedBuild | undefined;
}

/** Serializes build edits and exports through the mutation queue and reports errors. */
function useEditRunner(context: BuildEditsContext): EditRunnerState {
  const { client, build, buildGenerationRef, queue, setBuild, setError, setNotice } = context;
  const [entry, setEntry] = useState<ExportEntry>();
  const { applyBuild, latestBuildRef } = useApplyBuild(build, setBuild, setNotice);
  const failuresRef = useRef<string[]>([]);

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
      run(async () =>
        queue.enqueue(async () => {
          const exported = await client.exportBuild();
          setEntry({ build: latestBuildRef.current, exported });
          setNotice("Exported the active build.");
          return exported;
        }),
      ),
    [client, latestBuildRef, queue, run, setNotice],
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

  return { edit, editBatch, editWithError, exportBuild, exported: currentExport(entry, build) };
}

export { useEditRunner };
export type { BuildEditsContext, ItemEditRunners };
