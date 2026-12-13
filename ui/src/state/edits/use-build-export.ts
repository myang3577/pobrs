import type { BuildView, ExportedBuild, IpcClient } from "../../backend/types";
import { useCallback, useEffect, useMemo, useState } from "react";
import type { BuildSnapshot } from "../use-snapshot";
import type { MutationQueue } from "../mutation-queue";

interface BuildExportContext extends BuildSnapshot {
  readonly buildSnapshotRef: { readonly current: BuildSnapshot };
  readonly client: Pick<IpcClient, "exportBuild">;
  readonly queue: MutationQueue;
}

interface ExportEntry {
  readonly snapshot: BuildSnapshot;
  readonly exported: ExportedBuild;
}

interface BuildExport {
  /**
   * Queues an export that reads the backend. `onExported` runs in queue order. The caller reports
   * success or failure.
   */
  readonly requestExport: (
    onExported?: (exported: ExportedBuild) => void,
  ) => Promise<ExportedBuild>;
  readonly exportBuildQuietly: () => Promise<boolean>;
  /** The last export, while the build has not changed and no mutation failed after it. */
  readonly exported: ExportedBuild | undefined;
}

function currentExport(
  entry: ExportEntry | undefined,
  build: BuildView | undefined,
  buildRevision: number,
): ExportedBuild | undefined {
  if (entry?.snapshot.build === build && entry?.snapshot.buildRevision === buildRevision) {
    return entry.exported;
  }
  return undefined;
}

/** Exports the committed build and keeps the last export for Preview. */
function useBuildExport(context: BuildExportContext): BuildExport {
  const { build, buildRevision, buildSnapshotRef, client, queue } = context;
  const [entry, setEntry] = useState<ExportEntry>();
  const enqueueExport = useMemo(() => queue.share<ExportedBuild>(), [queue]);
  // A failed mutation can commit before it fails, so the last export can be stale.
  useEffect(
    () =>
      queue.onFailure(() => {
        setEntry(undefined);
      }),
    [queue],
  );
  const requestExport = useCallback(
    async (onExported?: (exported: ExportedBuild) => void): Promise<ExportedBuild> =>
      enqueueExport(async () => {
        const snapshot = buildSnapshotRef.current;
        const exported = await client.exportBuild();
        setEntry({ exported, snapshot });
        return exported;
      }, onExported),
    [buildSnapshotRef, client, enqueueExport],
  );
  const exportBuildQuietly = useCallback(async (): Promise<boolean> => {
    try {
      await requestExport();
      return true;
    } catch {
      return false;
    }
  }, [requestExport]);
  return {
    exportBuildQuietly,
    exported: currentExport(entry, build, buildRevision),
    requestExport,
  };
}

export { useBuildExport };
