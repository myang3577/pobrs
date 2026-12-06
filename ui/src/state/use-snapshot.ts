// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AppStatus, BuildView, GameAssetManifest, IpcClient } from "../backend/types";
import { useCallback, useRef, useState } from "react";
import { errorMessage } from "../backend/ipc";
import { useGameAssetManifest } from "../assets/use-asset-manifest";

function requireFulfilled<TValue>(result: PromiseSettledResult<TValue>): TValue {
  if (result.status === "rejected") {
    throw new Error(errorMessage(result.reason));
  }
  return result.value;
}

/** Passes the value of a fulfilled result to `apply`. A rejected result changes nothing. */
function applyFulfilled<TValue>(
  result: PromiseSettledResult<TValue>,
  apply: (value: TValue) => void,
): void {
  if (result.status === "fulfilled") {
    apply(result.value);
  }
}

interface SnapshotResults {
  readonly statusResult: PromiseSettledResult<AppStatus>;
  readonly buildResult: PromiseSettledResult<BuildView | undefined>;
}

async function fetchSnapshot(
  client: IpcClient,
  knownBuild: BuildView | undefined,
): Promise<SnapshotResults> {
  if (knownBuild !== undefined) {
    const [statusResult] = await Promise.allSettled([client.getAppStatus()]);
    return { buildResult: { status: "fulfilled", value: knownBuild }, statusResult };
  }
  const [statusResult, buildResult] = await Promise.allSettled([
    client.getAppStatus(),
    client.getBuildView(),
  ]);
  return { buildResult, statusResult };
}

/** Backend status, active build, and asset manifest. `refresh` reloads with stale protection. */
function useSnapshot(client: IpcClient): {
  assetManifest: GameAssetManifest | undefined;
  status: AppStatus | undefined;
  build: BuildView | undefined;
  buildRevision: number;
  setBuild: (build: BuildView) => void;
  refresh: (knownBuild?: BuildView) => Promise<AppStatus>;
} {
  const [status, setStatus] = useState<AppStatus>();
  const [build, setBuild] = useState<BuildView>();
  const [buildRevision, setBuildRevision] = useState(0);
  const updateBuild = useCallback((next: BuildView | undefined) => {
    setBuild(next);
    setBuildRevision((prev) => prev + 1);
  }, []);
  // A refresh that finishes after a newer one started has stale data and must not apply it.
  const sequenceRef = useRef(0);
  const refresh = useCallback(
    async (knownBuild?: BuildView): Promise<AppStatus> => {
      sequenceRef.current += 1;
      const sequence = sequenceRef.current;
      const { statusResult, buildResult } = await fetchSnapshot(client, knownBuild);
      if (sequence === sequenceRef.current) {
        applyFulfilled(statusResult, setStatus);
        applyFulfilled(buildResult, updateBuild);
      }
      const nextStatus = requireFulfilled(statusResult);
      requireFulfilled(buildResult);
      return nextStatus;
    },
    [client, updateBuild],
  );
  const activeGame = status?.active_game ?? "poe1";
  const loaded = status !== undefined && status.loaded_games.includes(activeGame);
  const assetManifest = useGameAssetManifest(client, activeGame, loaded);
  return { assetManifest, build, buildRevision, refresh, setBuild: updateBuild, status };
}

export { useSnapshot };
