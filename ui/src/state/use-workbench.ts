// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AppStatus, BuildView, Game, IpcClient, TreeGraphView } from "../backend/types";
import { useCallback, useEffect, useState } from "react";
import type { BuildEdits } from "./use-build-edits";
import { GAME_LABELS } from "../game-labels";
import { errorMessage } from "../backend/ipc";
import { useBuildEdits } from "./use-build-edits";

type Action = () => Promise<string>;

interface Workbench {
  readonly status: AppStatus | undefined;
  readonly build: BuildView | undefined;
  readonly tree: TreeGraphView | undefined;
  /** Message of the last failed action. Empty when none failed. */
  readonly error: string;
  /** Message of the last successful action. Empty when none succeeded. */
  readonly notice: string;
  readonly edits: BuildEdits;
  readonly handleSwitchGame: (game: Game) => Promise<void>;
  readonly handleImport: (input: string) => Promise<void>;
  readonly handleLoadData: (game: Game, dir: string) => Promise<void>;
}

interface TreeEntry {
  readonly game: Game;
  readonly graph: TreeGraphView | undefined;
}

/** Backend status and active build. `refresh` reloads both. */
function useSnapshot(client: IpcClient): {
  status: AppStatus | undefined;
  build: BuildView | undefined;
  setBuild: (build: BuildView) => void;
  refresh: () => Promise<void>;
} {
  const [status, setStatus] = useState<AppStatus>();
  const [build, setBuild] = useState<BuildView>();
  const refresh = useCallback(async (): Promise<void> => {
    const [statusResult, buildResult] = await Promise.allSettled([
      client.getAppStatus(),
      client.getBuildView(),
    ]);
    if (statusResult.status === "fulfilled") {
      setStatus(statusResult.value);
    }
    if (buildResult.status === "fulfilled") {
      setBuild(buildResult.value);
    }
    if (statusResult.status === "rejected") {
      throw new Error(errorMessage(statusResult.reason));
    }
    if (buildResult.status === "rejected") {
      throw new Error(errorMessage(buildResult.reason));
    }
  }, [client]);
  return { build, refresh, setBuild, status };
}

/** Banner messages, and `run`, which runs an action, then refreshes. A failure sets the error. */
function useBanners(refresh: () => Promise<void>): {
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
        setNotice(await action());
        await refresh();
      } catch (error_) {
        setNotice("");
        setError(errorMessage(error_));
      }
    },
    [refresh],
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

function useActions(
  client: IpcClient,
  run: (action: Action) => Promise<void>,
  bumpTreeRevision: () => void,
): Pick<Workbench, "handleImport" | "handleLoadData" | "handleSwitchGame"> {
  const handleSwitchGame = useCallback(
    async (game: Game) => {
      await run(async () => {
        await client.switchGame(game);
        return "";
      });
    },
    [client, run],
  );
  const handleImport = useCallback(
    async (input: string) => {
      await run(async () => {
        const summary = await client.importBuild(input);
        bumpTreeRevision();
        const name = summary.ascend_class_name ?? summary.class_name ?? "build";
        const state = evaluationText(summary.evaluated);
        return `Imported ${GAME_LABELS[summary.game]} ${name}, level ${summary.level} (${state}).`;
      });
    },
    [bumpTreeRevision, client, run],
  );
  const handleLoadData = useCallback(
    async (game: Game, dir: string) => {
      await run(async () => {
        await client.loadGameData(game, dir);
        bumpTreeRevision();
        return `Loaded ${GAME_LABELS[game]} game data.`;
      });
    },
    [bumpTreeRevision, client, run],
  );
  return { handleImport, handleLoadData, handleSwitchGame };
}

/** Holds the backend state of the workbench and the actions that change it. */
function useWorkbench(client: IpcClient): Workbench {
  const { build, refresh, setBuild, status } = useSnapshot(client);
  const { error, notice, run, setError, setNotice } = useBanners(refresh);
  const [treeRevision, setTreeRevision] = useState(0);
  const bumpTreeRevision = useCallback(() => {
    setTreeRevision((prev) => prev + 1);
  }, []);
  const game = status?.active_game;
  const loaded = game !== undefined && (status?.loaded_games.includes(game) ?? false);
  const tree = useTree({ client, game, loaded, revision: treeRevision }, setError);
  const actions = useActions(client, run, bumpTreeRevision);
  const edits = useBuildEdits({ build, client, setBuild, setError, setNotice });
  return { ...actions, build, edits, error, notice, status, tree };
}

export { useWorkbench };
export type { Workbench };
