// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AppStatus, BuildView, Game, IpcClient, TreeGraphView } from "../backend/types";
import { useCallback, useEffect, useMemo, useState } from "react";
import type { BuildEdits } from "./use-build-edits";
import { GAME_LABELS } from "../game-labels";
import { errorMessage } from "../backend/ipc";
import { useBuildEdits } from "./use-build-edits";

interface ActionOutput {
  readonly notice: string;
  readonly treeGame?: Game;
}

type Action = () => Promise<ActionOutput>;

/** The builds saved on this computer. */
interface SavedBuilds {
  readonly list: () => Promise<readonly string[]>;
  /** Saves the active build. Resolves to the names of all saved builds. */
  readonly save: (name: string) => Promise<readonly string[]>;
  /** Resolves to the names of the remaining saved builds. */
  readonly remove: (name: string) => Promise<readonly string[]>;
  /** Makes a saved build the active build. */
  readonly load: (name: string) => Promise<void>;
}

interface Workbench {
  readonly status: AppStatus | undefined;
  readonly build: BuildView | undefined;
  readonly buildRevision: number;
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

/** Backend status and active build. `refresh` reloads both. */
function useSnapshot(client: IpcClient): {
  status: AppStatus | undefined;
  build: BuildView | undefined;
  buildRevision: number;
  setBuild: (build: BuildView) => void;
  refresh: () => Promise<AppStatus>;
} {
  const [status, setStatus] = useState<AppStatus>();
  const [build, setBuild] = useState<BuildView>();
  const [buildRevision, setBuildRevision] = useState(0);
  const updateBuild = useCallback((next: BuildView | undefined) => {
    setBuild(next);
    setBuildRevision((prev) => prev + 1);
  }, []);
  const refresh = useCallback(async (): Promise<AppStatus> => {
    const [statusResult, buildResult] = await Promise.allSettled([
      client.getAppStatus(),
      client.getBuildView(),
    ]);
    if (statusResult.status === "fulfilled") {
      setStatus(statusResult.value);
    }
    if (buildResult.status === "fulfilled") {
      updateBuild(buildResult.value);
    }
    const nextStatus = requireFulfilled(statusResult);
    requireFulfilled(buildResult);
    return nextStatus;
  }, [client, updateBuild]);
  return { build, buildRevision, refresh, setBuild: updateBuild, status };
}

/** Banner messages, and `run`, which runs an action, then refreshes. A failure sets the error. */
function useBanners(
  refresh: () => Promise<AppStatus>,
  bumpTreeRevision: () => void,
): {
  error: string;
  notice: string;
  setError: (message: string) => void;
  setNotice: (message: string) => void;
  run: (action: Action) => Promise<void>;
} {
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const run = useCallback(
    async (action: Action): Promise<void> => {
      setError("");
      try {
        const output = await action();
        setNotice(output.notice);
        const nextStatus = await refresh();
        if (output.treeGame !== undefined && nextStatus.active_game === output.treeGame) {
          bumpTreeRevision();
        }
      } catch (error_) {
        setNotice("");
        setError(errorMessage(error_));
      }
    },
    [bumpTreeRevision, refresh],
  );
  useEffect(() => {
    async function load(): Promise<void> {
      try {
        await refresh();
      } catch (error_) {
        setError(errorMessage(error_));
      }
    }
    void load();
  }, [refresh]);
  return { error, notice, run, setError, setNotice };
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

function useSavedBuilds(client: IpcClient, run: (action: Action) => Promise<void>): SavedBuilds {
  return useMemo(
    () => ({
      list: async () => client.listSavedBuilds(),
      load: async (name) =>
        run(async () => {
          const view = await client.loadSavedBuild(name);
          return { notice: `Loaded saved build "${name}".`, treeGame: view.game };
        }),
      remove: async (name) => client.deleteSavedBuild(name),
      save: async (name) => client.saveBuild(name),
    }),
    [client, run],
  );
}

function useActions(
  client: IpcClient,
  run: (action: Action) => Promise<void>,
): Pick<
  Workbench,
  "handleImport" | "handleLoadData" | "handleNewBuild" | "handleSwitchGame" | "savedBuilds"
> {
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
        await client.newBuild(game);
        return { notice: `Started a new ${GAME_LABELS[game]} build.`, treeGame: game };
      });
    },
    [client, run],
  );
  const savedBuilds = useSavedBuilds(client, run);
  return { handleImport, handleLoadData, handleNewBuild, handleSwitchGame, savedBuilds };
}

/** Holds the backend state of the workbench and the actions that change it. */
function useWorkbench(client: IpcClient): Workbench {
  const { build, buildRevision, refresh, setBuild, status } = useSnapshot(client);
  const [treeRevision, setTreeRevision] = useState(0);
  const bumpTreeRevision = useCallback(() => {
    setTreeRevision((prev) => prev + 1);
  }, []);
  const { error, notice, run, setError, setNotice } = useBanners(refresh, bumpTreeRevision);
  const game = status?.active_game;
  const loaded = game !== undefined && (status?.loaded_games.includes(game) ?? false);
  const tree = useTree({ client, game, loaded, revision: treeRevision }, setError);
  const actions = useActions(client, run);
  const edits = useBuildEdits({ build, client, setBuild, setError, setNotice });
  return { ...actions, build, buildRevision, edits, error, notice, status, tree };
}

export { useWorkbench };
export type { SavedBuilds, Workbench };
