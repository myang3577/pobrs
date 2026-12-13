// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AppStatus,
  BuildView,
  Game,
  GameAssetManifest,
  IpcClient,
  TreeGraphView,
} from "../backend/types";
import { useEffect, useMemo, useState } from "react";
import type { BuildEdits } from "./edits/use-build-edits";
import type { TabDrafts } from "./use-tab-drafts";
import type { ViewStateEdits } from "../shared/view-state-edits";
import type { WorkbenchActions } from "./workbench-actions";
import { createMutationQueue } from "./mutation-queue";
import { errorMessage } from "../backend/ipc";
import { useActions } from "./workbench-actions";
import { useBanners } from "./use-banners";
import { useBuildEdits } from "./edits/use-build-edits";
import { useSnapshot } from "./use-snapshot";
import { useTabDrafts } from "./use-tab-drafts";
import { useViewStateEdits } from "../shared/view-state-edits";

interface Workbench extends WorkbenchActions {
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
  /** Changes of the view state that a save writes. */
  readonly viewState: ViewStateEdits;
  /** Unsaved Notes and Custom Modifiers drafts that outlive a tab switch. */
  readonly drafts: TabDrafts;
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

/** Holds the backend state of the workbench and the actions that change it. */
function useWorkbench(client: IpcClient): Workbench {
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
    buildRevision: snapshot.buildRevision,
    buildSnapshotRef: snapshot.buildSnapshotRef,
    client,
    queue,
    setBuild: snapshot.setBuild,
    setError: banners.setError,
    setNotice: banners.setNotice,
  });
  const viewState = useViewStateEdits({
    buildGenerationRef: banners.buildGenerationRef,
    patchBuild: snapshot.patchBuild,
    queue,
    setError: banners.setError,
    setViewState: client.setViewState,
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
    viewState,
  };
}

export { useWorkbench };
export type { Workbench };
