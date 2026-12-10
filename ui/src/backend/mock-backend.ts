// Demo fixtures mirror the JSON that the Rust commands return, including null and field order.
/* oxlint-disable eslint/no-ternary, eslint/sort-keys, unicorn/no-null */
/* oxlint-disable typescript/prefer-readonly-parameter-types, typescript/require-await */

import type { AppStatus, BuildImportSummary, BuildView, Game, IpcClient } from "./types";
import {
  BASE_STATS,
  GAME_STATS,
  TREE_VERSIONS,
  blankBuild,
  demoBuild,
  demoTree,
} from "./mock-demo";
import type { Direction, MockHistory } from "./mock-saved";
import {
  allocateNodes,
  mockNodePower,
  removeConfig,
  setCharacterChoices,
  setConfig,
  setCustomModBlocks,
  setHeader,
  setTreeJewel,
  toggleNode,
} from "./mock-edits";
import {
  buildContentKey,
  clearHistory,
  createHistory,
  deleteSavedBuild,
  isUntouchedCopy,
  markClean,
  recordEdit,
  saveBuild,
  savedBuild,
  savedNames,
  stepHistory,
  validSavedName,
  withFlags,
} from "./mock-saved";
import {
  copySetSnapshots,
  createSetMockCommands,
  createTimelessMockCommands,
  createTreeToolsMockCommands,
  syncBuildTreeSpecUsage,
} from "./mock-build/sets";
import { createNativeMockCommands, exportOf, importMockBuild } from "./mock-build/native";
import {
  previewItemDiff,
  previewMasteryEffect,
  previewNodeDiff,
  previewNodesAllocation,
  recalculate,
  setMasteryEffect,
} from "./mock-stats";
import { createItemMockCommands } from "./mock-build/items";
import { createSkillMockCommands } from "./mock-build/skill-commands";

const UPSTREAM: Readonly<Record<Game, string>> = {
  poe1: "PathOfBuildingCommunity/PathOfBuilding",
  poe2: "PathOfBuildingCommunity/PathOfBuilding-PoE2",
};

interface MockState {
  activeGame: Game;
  build: BuildView | undefined;
  readonly loaded: Set<Game>;
  /** The data directories that loaded, as the desktop app remembers them. */
  readonly dirs: Map<Game, string>;
  readonly history: MockHistory;
}

function requireBuild(state: MockState): BuildView {
  if (state.build === undefined) {
    throw new Error("no build is imported");
  }
  return state.build;
}

function recalculateNext(current: BuildView, edited: BuildView): BuildView {
  const withInherited = copySetSnapshots(current, edited);
  const baseStats = { ...BASE_STATS, ...GAME_STATS[current.game] };
  const recalculated = recalculate(withInherited, baseStats, demoTree(current.game));
  return syncBuildTreeSpecUsage(copySetSnapshots(withInherited, recalculated));
}

/** Applies an edit to the active build, recalculates it, and returns the new view. */
function applyEdit(state: MockState, edit: (build: BuildView) => BuildView): BuildView {
  const current = requireBuild(state);
  const next = recalculateNext(current, edit(current));
  if (buildContentKey(next) === buildContentKey(current)) {
    // An edit that changes nothing is not an undo step.
    return current;
  }
  recordEdit(state.history, current);
  state.build = withFlags(state.history, next);
  return state.build;
}

/** Makes `build` the active build of its game, with a clean history. */
function startBuild(state: MockState, build: BuildView, name: string | null = null): BuildView {
  clearHistory(state.history);
  markClean(state.history, build, name);
  state.build = withFlags(state.history, build);
  state.activeGame = build.game;
  return state.build;
}

function stepBuild(state: MockState, direction: Direction): BuildView {
  state.build = stepHistory(state.history, requireBuild(state), direction);
  return state.build;
}

function statusOf(state: MockState): AppStatus {
  const { build } = state;
  return {
    active_build:
      build === undefined
        ? null
        : {
            game: build.game,
            class_name: build.class_name,
            ascend_class_name: build.ascend_class_name,
            level: build.level,
            target_version: null,
          },
    active_game: state.activeGame,
    loaded_games: [...state.loaded],
    poe1_data_dir: state.dirs.get("poe1") ?? null,
    poe2_data_dir: state.dirs.get("poe2") ?? null,
    restore_errors: [],
    poe1: { game: "poe1", target_tree_version: TREE_VERSIONS.poe1, upstream_repo: UPSTREAM.poe1 },
    poe2: { game: "poe2", target_tree_version: TREE_VERSIONS.poe2, upstream_repo: UPSTREAM.poe2 },
  };
}

function importInto(state: MockState, input: string): BuildImportSummary {
  const build = startBuild(state, importMockBuild(input, state.loaded));
  const { class_name, ascend_class_name, level, evaluated, game, stats, warnings } = build;
  return { ascend_class_name, class_name, evaluated, game, level, stats, warnings };
}

function loadInto(state: MockState, game: Game, dir: string): AppStatus {
  if (dir.trim() === "") {
    throw new Error("data directory is empty");
  }
  state.loaded.add(game);
  state.dirs.set(game, dir.trim());
  if (state.build?.game === game) {
    // The startup blank build picks up the class start of the loaded tree.
    const next = isUntouchedCopy(state.history, state.build, blankBuild(game, false))
      ? blankBuild(game, true)
      : demoBuild(game, true);
    startBuild(state, next, state.history.activeName);
  }
  return statusOf(state);
}

function loadedPreviewContext(state: MockState): {
  readonly baseStats: Readonly<Record<string, number | null>>;
  readonly build: BuildView;
  readonly tree: ReturnType<typeof demoTree>;
} {
  const build = requireBuild(state);
  if (!state.loaded.has(build.game)) {
    throw new Error(`no game data loaded for ${build.game}`);
  }
  return {
    baseStats: { ...BASE_STATS, ...GAME_STATS[build.game] },
    build,
    tree: demoTree(build.game),
  };
}

function createSavedMockCommands(
  state: MockState,
): Pick<
  IpcClient,
  | "deleteSavedBuild"
  | "listSavedBuilds"
  | "loadSavedBuild"
  | "redoBuild"
  | "saveBuild"
  | "undoBuild"
> {
  return {
    deleteSavedBuild: async (name) => {
      const names = deleteSavedBuild(state.history, name);
      if (state.build !== undefined) {
        state.build = withFlags(state.history, state.build);
      }
      return names;
    },
    listSavedBuilds: async () => savedNames(state.history),
    loadSavedBuild: async (name) =>
      startBuild(state, savedBuild(state.history, name), validSavedName(name)),
    redoBuild: async () => stepBuild(state, "redo"),
    saveBuild: async (name) => {
      const build = requireBuild(state);
      const names = saveBuild(state.history, build, name);
      state.build = withFlags(state.history, build);
      return names;
    },
    undoBuild: async () => stepBuild(state, "undo"),
  };
}

/** In-memory backend for a plain browser and tests. Rust owns the real XML and share code codec. */
function createMockClient(): IpcClient {
  const state: MockState = {
    activeGame: "poe1",
    build: undefined,
    dirs: new Map(),
    history: createHistory(),
    loaded: new Set(),
  };
  startBuild(state, blankBuild("poe1", false));
  function edit(fn: (build: BuildView) => BuildView): BuildView {
    return applyEdit(state, fn);
  }
  async function runPreview<TResult>(
    fn: (ctx: ReturnType<typeof loadedPreviewContext>) => TResult,
  ): Promise<TResult> {
    return fn(loadedPreviewContext(state));
  }
  const treeTools = {
    edit,
    loadedContext: (): ReturnType<typeof loadedPreviewContext> => loadedPreviewContext(state),
    requireBuild: (): BuildView => requireBuild(state),
  };
  return {
    isMock: true,
    ...createItemMockCommands(edit, {
      activeGame: () => state.build?.game ?? state.activeGame,
      loaded: state.loaded,
      loadedContext: treeTools.loadedContext,
      recalculate,
    }),
    ...createNativeMockCommands({
      activeGame: () => state.build?.game ?? state.activeGame,
      history: state.history,
      importBuild: (input) => importInto(state, input),
      loaded: state.loaded,
      requireBuild: treeTools.requireBuild,
    }),
    ...createSetMockCommands(edit),
    ...createSkillMockCommands(edit, { build: () => state.build, loaded: state.loaded }),
    ...createTreeToolsMockCommands(treeTools),
    ...createTimelessMockCommands(treeTools),
    allocatePassiveNodes: async (nodeIds, weaponSet) =>
      edit((build) => allocateNodes(build, nodeIds, { tree: demoTree(build.game), weaponSet })),
    newBuild: async (game) => startBuild(state, blankBuild(game, state.loaded.has(game))),
    computeNodePower: async (stat, weaponSet) => {
      const { baseStats, build, tree } = loadedPreviewContext(state);
      return mockNodePower(build, stat, {
        evaluate: (path) =>
          recalculate(allocateNodes(build, path, { tree, weaponSet }), baseStats, tree).stats,
        tree,
        weaponSet,
      });
    },
    previewNodesAllocation: async (nodeIds, weaponSet) =>
      runPreview((ctx) => previewNodesAllocation(ctx.build, nodeIds, { ...ctx, weaponSet })),
    previewEquipItem: async (slot, rawText) =>
      runPreview((ctx) => previewItemDiff(ctx.build, { mode: "equip", rawText, slot }, ctx)),
    previewUpdateItemText: async (slot, rawText) =>
      runPreview((ctx) => previewItemDiff(ctx.build, { mode: "update", rawText, slot }, ctx)),
    getAppStatus: async () => statusOf(state),
    getBuildView: async () => state.build,
    getTreeViewportData: async (game) => (state.loaded.has(game) ? demoTree(game) : undefined),
    importBuild: async (input) => importInto(state, input),
    exportBuild: async () => exportOf(requireBuild(state)),
    previewMasteryEffect: async (nodeId, effectId) =>
      runPreview((ctx) => previewMasteryEffect(ctx.build, { effectId, nodeId }, ctx)),
    previewNodeToggle: async (nodeId, weaponSet) =>
      runPreview((ctx) => previewNodeDiff(ctx.build, nodeId, { ...ctx, weaponSet })),
    removeConfigInput: async (name) => edit((build) => removeConfig(build, name)),
    setBuildHeader: async (input) => edit((build) => setHeader(build, input)),
    setCharacterChoices: async (input) => edit((build) => setCharacterChoices(build, input)),
    setConfigInput: async (name, value) => edit((build) => setConfig(build, name, value)),
    setCustomModBlocks: async (blocks) => edit((build) => setCustomModBlocks(build, blocks)),
    setMasteryEffect: async (nodeId, effectId) =>
      edit((build) => setMasteryEffect(build, { effectId, nodeId }, demoTree(build.game))),
    setTreeJewel: async (nodeId, itemId) => edit((build) => setTreeJewel(build, nodeId, itemId)),
    togglePassiveNode: async (nodeId, weaponSet) =>
      edit((build) => toggleNode(build, nodeId, { tree: demoTree(build.game), weaponSet })),
    updateNotes: async (notes) => edit((build) => ({ ...build, notes })),
    loadGameData: async (game, dir) => loadInto(state, game, dir),
    ...createSavedMockCommands(state),
    switchGame: async (game) => {
      if (state.build?.game !== game) {
        startBuild(state, blankBuild(game, state.loaded.has(game)));
      }
      return statusOf(state);
    },
  };
}

export { createMockClient };
