// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AppStatus, BuildView, Game, GameAssetManifest, IpcClient } from "../backend/types";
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

function dataDirOf(status: AppStatus | undefined, game: Game): string {
  if (game === "poe1") {
    return status?.poe1_data_dir ?? "";
  }
  return status?.poe2_data_dir ?? "";
}

function useAssetSnapshot(
  client: IpcClient,
  status: AppStatus | undefined,
): {
  readonly assetManifest: GameAssetManifest | undefined;
  readonly assetRevision: number;
  readonly invalidateAssets: (game: Game) => void;
} {
  const [revisions, setRevisions] = useState<Readonly<Record<Game, number>>>({
    poe1: 0,
    poe2: 0,
  });
  const invalidateAssets = useCallback((game: Game) => {
    setRevisions((prev) => ({ ...prev, [game]: prev[game] + 1 }));
  }, []);
  const activeGame = status?.active_game ?? "poe1";
  const loaded = status !== undefined && status.loaded_games.includes(activeGame);
  const assetRevision = revisions[activeGame];
  const assetManifest = useGameAssetManifest(client, {
    game: activeGame,
    loaded,
    revision: `${assetRevision}:${dataDirOf(status, activeGame)}`,
  });
  return { assetManifest, assetRevision, invalidateAssets };
}

/** Backend status, active build, and asset manifest. `refresh` reloads with stale protection. */
function useSnapshot(client: IpcClient): {
  assetManifest: GameAssetManifest | undefined;
  assetRevision: number;
  invalidateAssets: (game: Game) => void;
  status: AppStatus | undefined;
  build: BuildView | undefined;
  buildRevision: number;
  setBuild: (build: BuildView) => void;
  /** Changes the build without a new revision, for state that no calculation reads. */
  patchBuild: (patch: (build: BuildView) => BuildView) => void;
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
  const patchBuild = useCallback((patch: (build: BuildView) => BuildView) => {
    setBuild((prev) => prev && patch(prev));
  }, []);
  const assets = useAssetSnapshot(client, status);
  return { ...assets, build, buildRevision, patchBuild, refresh, setBuild: updateBuild, status };
}

export { useSnapshot };
