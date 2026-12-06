// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable eslint/max-lines, typescript/prefer-readonly-parameter-types */

import type {
  AffixQuery,
  AllocMode,
  AppStatus,
  BuildImportSummary,
  BuildView,
  CalcsSkillTarget,
  Game,
  GameAssetManifest,
  IpcClient,
  PickRequest,
  PowerStat,
  RankAnointsInput,
  RankSupportGemsInput,
  RankUniquesInput,
  TreeGraphView,
} from "../backend/types";
import { useCallback, useEffect, useMemo, useState } from "react";
import type { Banners } from "./use-banners";
import type { BuildEdits } from "./use-build-edits";
import { GAME_LABELS } from "../shared/game-labels";
import type { SavedBuilds } from "./use-saved-builds";
import type { TabDrafts } from "./use-tab-drafts";
import { createMutationQueue } from "./mutation-queue";
import { errorMessage } from "../backend/ipc";
import { useBanners } from "./use-banners";
import { useBuildEdits } from "./use-build-edits";
import { useSavedBuilds } from "./use-saved-builds";
import { useSnapshot } from "./use-snapshot";
import { useTabDrafts } from "./use-tab-drafts";

type WorkbenchQueries = Pick<
  IpcClient,
  | "availableItemAffixes"
  | "clusterJewelAffixes"
  | "clusterJewelCatalog"
  | "compareTreeSpecs"
  | "computeNodePower"
  | "exportActiveTreeUrl"
  | "findTimelessSeeds"
  | "getStatBreakdown"
  | "inspectCalcs"
  | "listBaseItems"
  | "listGems"
  | "listRunes"
  | "listUniques"
  | "pickPath"
  | "rankAnoints"
  | "rankSupportGems"
  | "rankUniquesForSlot"
  | "timelessFinderCatalog"
>;

interface Workbench extends WorkbenchQueries {
  readonly status: AppStatus | undefined;
  readonly build: BuildView | undefined;
  readonly buildRevision: number;
  /** Grows each time a new, imported, or loaded build replaces the active build. */
  readonly buildGeneration: number;
  readonly tree: TreeGraphView | undefined;
  readonly assetManifest: GameAssetManifest | undefined;
  /** Increments when game data reloads so asset URLs and sheet caches refresh. */
  readonly assetRevision: number;
  /** Message of the last failed action. Empty when none failed. */
  readonly error: string;
  /** Message of the last successful action. Empty when none succeeded. */
  readonly notice: string;
  readonly edits: BuildEdits;
  readonly savedBuilds: SavedBuilds;
  /** Unsaved Notes and Custom Modifiers drafts that outlive a tab switch. */
  readonly drafts: TabDrafts;
  readonly handleSwitchGame: (game: Game) => Promise<void>;
  readonly handleImport: (input: string) => Promise<void>;
  readonly handleImportFile: (path: string) => Promise<void>;
  readonly handleExportFile: (path: string) => Promise<void>;
  readonly handleNewBuild: (game: Game) => Promise<void>;
  readonly handleLoadData: (game: Game, dir: string) => Promise<void>;
}

interface TreeEntry {
  readonly game: Game;
  readonly graph: TreeGraphView | undefined;
}

interface TreeRequest {
  readonly client: IpcClient;
  readonly game: Game | undefined;
  readonly loaded: boolean;
  readonly revision: number;
  /** The tree version of the active spec. A change reloads the graph. */
  readonly treeVersion: string | undefined;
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
  const { client, game, loaded, revision, treeVersion } = request;
  useEffect(() => {
    let current = true;
    async function load(): Promise<void> {
      try {
        const next = await fetchTree({ client, game, loaded, revision, treeVersion });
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
  }, [client, game, loaded, onError, revision, treeVersion]);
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

function importOutcome(summary: BuildImportSummary): {
  readonly notice: string;
  readonly replacesBuild: true;
  readonly treeGame: Game;
} {
  const name = summary.ascend_class_name ?? summary.class_name ?? "build";
  const state = evaluationText(summary.evaluated);
  return {
    notice: `Imported ${GAME_LABELS[summary.game]} ${name}, level ${summary.level} (${state}).`,
    replacesBuild: true,
    treeGame: summary.game,
  };
}

function createQueries(client: IpcClient): WorkbenchQueries {
  return {
    availableItemAffixes: async (itemId: number, query?: AffixQuery) =>
      client.availableItemAffixes(itemId, query),
    clusterJewelAffixes: async (baseName: string, skillId: string) =>
      client.clusterJewelAffixes(baseName, skillId),
    clusterJewelCatalog: async () => client.clusterJewelCatalog(),
    compareTreeSpecs: async (baseSpecIndex: number, targetSpecIndex: number) =>
      client.compareTreeSpecs(baseSpecIndex, targetSpecIndex),
    computeNodePower: async (stat: PowerStat, weaponSet: AllocMode) =>
      client.computeNodePower(stat, weaponSet),
    exportActiveTreeUrl: async () => client.exportActiveTreeUrl(),
    findTimelessSeeds: async (request) => client.findTimelessSeeds(request),
    getStatBreakdown: async (stat: string, target?: CalcsSkillTarget) =>
      client.getStatBreakdown(stat, target),
    inspectCalcs: async (target: CalcsSkillTarget) => client.inspectCalcs(target),
    listBaseItems: async (target: Game) => client.listBaseItems(target),
    listGems: async (target: Game) => client.listGems(target),
    listRunes: async (target: Game) => client.listRunes(target),
    listUniques: async (target: Game) => client.listUniques(target),
    pickPath: async (request: PickRequest) => client.pickPath(request),
    rankAnoints: async (input: RankAnointsInput) => client.rankAnoints(input),
    rankSupportGems: async (input: RankSupportGemsInput) => client.rankSupportGems(input),
    rankUniquesForSlot: async (input: RankUniquesInput) => client.rankUniquesForSlot(input),
    timelessFinderCatalog: async (jewelType) => client.timelessFinderCatalog(jewelType),
  };
}

type WorkbenchActions = Omit<
  Workbench,
  | "assetManifest"
  | "assetRevision"
  | "build"
  | "buildGeneration"
  | "buildRevision"
  | "drafts"
  | "edits"
  | "error"
  | "notice"
  | "status"
  | "tree"
>;

function useActions(
  client: IpcClient,
  banners: Pick<Banners, "run" | "runOrThrow">,
  invalidateAssets: (game: Game) => void,
): WorkbenchActions {
  const { run } = banners;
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
      await run(async () => importOutcome(await client.importBuild(input)));
    },
    [client, run],
  );
  const handleImportFile = useCallback(
    async (path: string) => {
      await run(async () => importOutcome(await client.importBuildFile(path)));
    },
    [client, run],
  );
  const handleExportFile = useCallback(
    async (path: string) => {
      await run(async () => {
        await client.exportBuildFile(path);
        return { notice: `Exported build XML to "${path}".` };
      });
    },
    [client, run],
  );
  const handleLoadData = useCallback(
    async (game: Game, dir: string) => {
      await run(async () => {
        await client.loadGameData(game, dir);
        invalidateAssets(game);
        return { notice: `Loaded ${GAME_LABELS[game]} game data.`, treeGame: game };
      });
    },
    [client, invalidateAssets, run],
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
  const queries = useMemo(() => createQueries(client), [client]);
  const savedBuilds = useSavedBuilds(client, banners);
  return {
    ...queries,
    handleExportFile,
    handleImport,
    handleImportFile,
    handleLoadData,
    handleNewBuild,
    handleSwitchGame,
    savedBuilds,
  };
}

/** Holds the backend state of the workbench and the actions that change it. */
function useWorkbench(client: IpcClient): Workbench {
  const queue = useMemo(() => createMutationQueue(), []);
  const {
    assetManifest,
    assetRevision,
    build,
    buildRevision,
    invalidateAssets,
    refresh,
    setBuild,
    status,
  } = useSnapshot(client);
  const banners = useBanners(queue, refresh);
  const { buildGeneration, error, notice, setError, setNotice, treeRevision } = banners;
  const game = status?.active_game;
  const loaded = game !== undefined && (status?.loaded_games.includes(game) ?? false);
  const tree = useTree(
    { client, game, loaded, revision: treeRevision, treeVersion: build?.tree_version ?? undefined },
    setError,
  );
  const actions = useActions(client, banners, invalidateAssets);
  const edits = useBuildEdits({ build, client, queue, setBuild, setError, setNotice });
  return {
    ...actions,
    assetManifest,
    assetRevision,
    build,
    buildGeneration,
    buildRevision,
    drafts: useTabDrafts(),
    edits,
    error,
    notice,
    status,
    tree,
  };
}

export { useWorkbench };
export type { Workbench };
export type { BuildView, Game, IpcClient } from "../backend/types";
