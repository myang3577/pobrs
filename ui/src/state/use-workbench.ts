// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Action, Banners } from "./use-banners";
import type { AppStatus, BuildView, Game, IpcClient, TreeGraphView } from "../backend/types";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { BuildEdits } from "./use-build-edits";
import { GAME_LABELS } from "../game-labels";
import type { MutationQueue } from "./mutation-queue";
import { createMutationQueue } from "./mutation-queue";
import { errorMessage } from "../backend/ipc";
import { useBanners } from "./use-banners";
import { useBuildEdits } from "./use-build-edits";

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

interface Workbench {
  readonly status: AppStatus | undefined;
  readonly build: BuildView | undefined;
  readonly buildRevision: number;
  /** Grows each time a new, imported, or loaded build replaces the active build. */
  readonly buildGeneration: number;
  readonly tree: TreeGraphView | undefined;
  /** Message of the last failed action. Empty when none failed. */
  readonly error: string;
  /** Message of the last successful action. Empty when none succeeded. */
  readonly notice: string;
  readonly edits: BuildEdits;
  readonly savedBuilds: SavedBuilds;
  readonly handleSwitchGame: (game: Game) => Promise<void>;
  readonly handleImport: (input: string) => Promise<void>;
  readonly handleNewBuild: (game: Game) => Promise<void>;
  readonly handleLoadData: (game: Game, dir: string) => Promise<void>;
}

interface TreeEntry {
  readonly game: Game;
  readonly graph: TreeGraphView | undefined;
}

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

/** Backend status and active build. `refresh` reloads both. */
function useSnapshot(client: IpcClient): {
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
  return { build, buildRevision, refresh, setBuild: updateBuild, status };
}

interface TreeRequest {
  readonly client: IpcClient;
  readonly game: Game | undefined;
  readonly loaded: boolean;
  readonly revision: number;
}

async function fetchTree(request: TreeRequest): Promise<TreeEntry | undefined> {
  if (request.game === undefined || !request.loaded) {
    return undefined;
  }
  const graph = await request.client.getTreeViewportData(request.game);
  return { game: request.game, graph };
}

/** The passive tree of the active game. `undefined` until the game data is loaded. */
function useTree(
  request: TreeRequest,
  onError: (message: string) => void,
): TreeGraphView | undefined {
  const [entry, setEntry] = useState<TreeEntry>();
  const { client, game, loaded, revision } = request;
  useEffect(() => {
    let current = true;
    async function load(): Promise<void> {
      try {
        const next = await fetchTree({ client, game, loaded, revision });
        if (current && next !== undefined) {
          setEntry(next);
        }
      } catch (error) {
        if (current) {
          onError(errorMessage(error));
        }
      }
    }
    void load();
    return (): void => {
      current = false;
    };
  }, [client, game, loaded, onError, revision]);
  if (!loaded || entry === undefined || entry.game !== game) {
    return undefined;
  }
  return entry.graph;
}

function evaluationText(evaluated: boolean): string {
  if (evaluated) {
    return "calculated";
  }
  return "not calculated: load game data";
}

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

function useActions(
  client: IpcClient,
  queue: MutationQueue,
  banners: Pick<Banners, "run" | "runOrThrow">,
): Pick<
  Workbench,
  "handleImport" | "handleLoadData" | "handleNewBuild" | "handleSwitchGame" | "savedBuilds"
> {
  const { run, runOrThrow } = banners;
  const handleSwitchGame = useCallback(
    async (game: Game) => {
      await run(async () => {
        await client.switchGame(game);
        return { notice: "" };
      });
    },
    [client, run],
  );
  const handleImport = useCallback(
    async (input: string) => {
      await run(async () => {
        const summary = await client.importBuild(input);
        const name = summary.ascend_class_name ?? summary.class_name ?? "build";
        const state = evaluationText(summary.evaluated);
        return {
          notice: `Imported ${GAME_LABELS[summary.game]} ${name}, level ${summary.level} (${state}).`,
          replacesBuild: true,
          treeGame: summary.game,
        };
      });
    },
    [client, run],
  );
  const handleLoadData = useCallback(
    async (game: Game, dir: string) => {
      await run(async () => {
        await client.loadGameData(game, dir);
        return { notice: `Loaded ${GAME_LABELS[game]} game data.`, treeGame: game };
      });
    },
    [client, run],
  );
  const handleNewBuild = useCallback(
    async (game: Game) => {
      await run(async () => {
        const view = await client.newBuild(game);
        return {
          build: view,
          notice: `Started a new ${GAME_LABELS[game]} build.`,
          replacesBuild: true,
          treeGame: game,
        };
      });
    },
    [client, run],
  );
  const savedBuilds = useSavedBuilds(client, queue, runOrThrow);
  return { handleImport, handleLoadData, handleNewBuild, handleSwitchGame, savedBuilds };
}

/** Holds the backend state of the workbench and the actions that change it. */
function useWorkbench(client: IpcClient): Workbench {
  const queue = useMemo(() => createMutationQueue(), []);
  const { build, buildRevision, refresh, setBuild, status } = useSnapshot(client);
  const banners = useBanners(queue, refresh);
  const { buildGeneration, error, notice, setError, setNotice, treeRevision } = banners;
  const game = status?.active_game;
  const loaded = game !== undefined && (status?.loaded_games.includes(game) ?? false);
  const tree = useTree({ client, game, loaded, revision: treeRevision }, setError);
  const actions = useActions(client, queue, banners);
  const edits = useBuildEdits({ build, client, queue, setBuild, setError, setNotice });
  return { ...actions, build, buildGeneration, buildRevision, edits, error, notice, status, tree };
}

export { useWorkbench };
export type { SavedBuilds, Workbench };
