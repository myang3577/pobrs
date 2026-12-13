import type { BuildView, ExportedBuild, IpcClient } from "../../backend/types";
import { useCallback, useMemo, useRef, useState } from "react";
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
  /** Queues an export. The caller reports success or failure. */
  readonly requestExport: () => Promise<ExportedBuild>;
  readonly exportBuildQuietly: () => Promise<boolean>;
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

/** Shares the export of the committed build between Preview and explicit export actions. */
function useBuildExport(context: BuildExportContext): BuildExport {
  const { build, buildRevision, buildSnapshotRef, client, queue } = context;
  const [entry, setEntry] = useState<ExportEntry>();
  const entryRef = useRef<ExportEntry>(undefined);
  const enqueueExport = useMemo(() => queue.share<ExportedBuild>(), [queue]);
  const requestExport = useCallback(
    async (): Promise<ExportedBuild> =>
      enqueueExport(async () => {
        const snapshot = buildSnapshotRef.current;
        const cached = currentExport(entryRef.current, snapshot.build, snapshot.buildRevision);
        if (cached !== undefined) {
          return cached;
        }
        const exported = await client.exportBuild();
        const next = { exported, snapshot };
        entryRef.current = next;
        setEntry(next);
        return exported;
      }),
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
