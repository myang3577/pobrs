// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AppStatus,
  BuildImportSummary,
  BuildView,
  Game,
  GameAssetManifest,
  IpcClient,
  TreeGraphView,
} from "../backend/types";
import { createIpcClient, errorMessage } from "../backend/ipc";
import { useEffect, useMemo, useState } from "react";
import type { Banners } from "./use-banners";
import type { BuildEdits } from "./use-build-edits";
import { GAME_LABELS } from "../shared/game-labels";
import type { SavedBuilds } from "./use-saved-builds";
import type { TabDrafts } from "./use-tab-drafts";
import { createMutationQueue } from "./mutation-queue";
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
  | "getGemTooltip"
  | "getStatBreakdown"
  | "inspectCalcs"
  | "listBaseItems"
  | "listGems"
  | "listRunes"
  | "listUniques"
  | "pickPath"
  | "previewMasteryEffect"
  | "rankAnoints"
  | "rankSupportGems"
  | "rankUniquesForSlot"
  | "timelessFinderCatalog"
>;

interface Workbench extends WorkbenchQueries {
  readonly isMock: boolean;
  readonly status: AppStatus | undefined;
  readonly build: BuildView | undefined;
  readonly buildRevision: number;
  /** Grows each time a new, imported, or loaded build replaces the active build. */
  readonly buildGeneration: number;
  /** Whether the active build came from an import. */
  readonly imported: boolean;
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
  readonly importsBuild: true;
  readonly notice: string;
  readonly replacesBuild: true;
  readonly treeGame: Game;
} {
  const name = summary.ascend_class_name ?? summary.class_name ?? "build";
  const state = evaluationText(summary.evaluated);
  return {
    importsBuild: true,
    notice: `Imported ${GAME_LABELS[summary.game]} ${name}, level ${summary.level} (${state}).`,
    replacesBuild: true,
    treeGame: summary.game,
  };
}

function createQueries(client: IpcClient): WorkbenchQueries {
  return {
    availableItemAffixes: async (...args) => client.availableItemAffixes(...args),
    clusterJewelAffixes: async (...args) => client.clusterJewelAffixes(...args),
    clusterJewelCatalog: async () => client.clusterJewelCatalog(),
    compareTreeSpecs: async (...args) => client.compareTreeSpecs(...args),
    computeNodePower: async (...args) => client.computeNodePower(...args),
    exportActiveTreeUrl: async () => client.exportActiveTreeUrl(),
    findTimelessSeeds: async (...args) => client.findTimelessSeeds(...args),
    getGemTooltip: async (...args) => client.getGemTooltip(...args),
    getStatBreakdown: async (...args) => client.getStatBreakdown(...args),
    inspectCalcs: async (...args) => client.inspectCalcs(...args),
    listBaseItems: async (...args) => client.listBaseItems(...args),
    listGems: async (...args) => client.listGems(...args),
    listRunes: async (...args) => client.listRunes(...args),
    listUniques: async (...args) => client.listUniques(...args),
    pickPath: async (...args) => client.pickPath(...args),
    previewMasteryEffect: async (...args) => client.previewMasteryEffect(...args),
    rankAnoints: async (...args) => client.rankAnoints(...args),
    rankSupportGems: async (...args) => client.rankSupportGems(...args),
    rankUniquesForSlot: async (...args) => client.rankUniquesForSlot(...args),
    timelessFinderCatalog: async (...args) => client.timelessFinderCatalog(...args),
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
  | "imported"
  | "isMock"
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
  const savedBuilds = useSavedBuilds(client, banners);
  return useMemo(
    () => ({
      ...createQueries(client),
      handleExportFile: async (path: string) => {
        await run(async () => {
          await client.exportBuildFile(path);
          return { notice: `Exported build XML to "${path}".` };
        });
      },
      handleImport: async (input: string) => {
        await run(async () => importOutcome(await client.importBuild(input)));
      },
      handleImportFile: async (path: string) => {
        await run(async () => importOutcome(await client.importBuildFile(path)));
      },
      handleLoadData: async (game: Game, dir: string) => {
        await run(async () => {
          await client.loadGameData(game, dir);
          invalidateAssets(game);
          return { notice: `Loaded ${GAME_LABELS[game]} game data.`, treeGame: game };
        });
      },
      handleNewBuild: async (game: Game) => {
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
      handleSwitchGame: async (game: Game) => {
        await run(async () => {
          await client.switchGame(game);
          return { notice: "", replacesBuild: true, treeGame: game };
        });
      },
      savedBuilds,
    }),
    [client, invalidateAssets, run, savedBuilds],
  );
}

/** Holds the backend state of the workbench and the actions that change it. */
function useWorkbench(providedClient?: IpcClient): Workbench {
  const client = useMemo(() => providedClient ?? createIpcClient(), [providedClient]);
  const queue = useMemo(() => createMutationQueue(), []);
  const snapshot = useSnapshot(client);
  const banners = useBanners(queue, snapshot.refresh);
  const game = snapshot.status?.active_game;
  const loaded = game !== undefined && (snapshot.status?.loaded_games.includes(game) ?? false);
  const tree = useTree(
    {
      client,
      game,
      loaded,
      revision: banners.treeRevision,
      treeVersion: snapshot.build?.tree_version ?? undefined,
    },
    banners.setError,
  );
  const actions = useActions(client, banners, snapshot.invalidateAssets);
  const edits = useBuildEdits({
    build: snapshot.build,
    buildGenerationRef: banners.buildGenerationRef,
    client,
    queue,
    setBuild: snapshot.setBuild,
    setError: banners.setError,
    setNotice: banners.setNotice,
  });
  return {
    ...actions,
    assetManifest: snapshot.assetManifest,
    assetRevision: snapshot.assetRevision,
    build: snapshot.build,
    buildGeneration: banners.buildGeneration,
    buildRevision: snapshot.buildRevision,
    drafts: useTabDrafts(),
    edits,
    error: banners.error,
    imported: banners.imported,
    isMock: client.isMock,
    notice: banners.notice,
    status: snapshot.status,
    tree,
  };
}

export { useWorkbench };
export type { Workbench };
