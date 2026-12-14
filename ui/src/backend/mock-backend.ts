// Demo fixtures mirror the JSON that the Rust commands return, including null and field order.
/* oxlint-disable eslint/no-ternary, eslint/sort-keys, unicorn/no-null */
/* oxlint-disable typescript/prefer-readonly-parameter-types, typescript/require-await */

import type {
  AppStatus,
  BuildImportSummary,
  BuildView,
  Game,
  ImportTarget,
  IpcClient,
} from "./types";
import {
  BASE_STATS,
  GAME_STATS,
  TREE_VERSIONS,
  UPSTREAM,
  blankBuild,
  demoBuild,
  demoTree,
} from "./mock-demo";
import type { Direction, MockHistory } from "./build-files/mock-history";
import {
  buildContentKey,
  clearHistory,
  createHistory,
  isUntouchedCopy,
  markClean,
  recordEdit,
  stepHistory,
  withFlags,
  withViewStateChange,
} from "./build-files/mock-history";
import {
  changeClass,
  editParty,
  previewMockConfigCheck,
  removeConfig,
  setCharacterChoices,
  setConfig,
  setCustomModBlocks,
  setHeader,
  withClassState,
} from "./mock-edits";
import { compareItem, previewItemDiff, rankItems, recalculate } from "./mock-stats";
import {
  copySetSnapshots,
  createSetMockCommands,
  createTimelessMockCommands,
  syncBuildTreeSpecUsage,
} from "./mock-build/sets";
import { createNativeMockCommands, exportOf, importMockBuild } from "./mock-build/native";
import {
  createSkillMockCommands,
  withGrantedGroups,
  withOptimiseSockets,
} from "./mock-build/skill-commands";
import { createItemMockCommands } from "./mock-build/items";
import { createPassiveMockCommands } from "./mock-build/passive/commands";

interface MockState {
  activeGame: Game;
  build: BuildView | undefined;
  readonly loaded: Set<Game>;
  /** The data directories that loaded, as the desktop app remembers them. */
  readonly dirs: Map<Game, string>;
  readonly history: MockHistory;
  /** Called when a new build replaces the active build. */
  onNewBuild: () => void;
}

function requireBuild(state: MockState): BuildView {
  if (state.build === undefined) {
    throw new Error("no build is imported");
  }
  return state.build;
}

/** The build with the groups that items grant and the Optimise Sockets buttons. */
function withViewState(build: BuildView): BuildView {
  const granted = withGrantedGroups(build);
  // The set snapshots belong to the build object, so the new object takes them.
  return copySetSnapshots(granted, withOptimiseSockets(granted));
}

function recalculateNext(current: BuildView, edited: BuildView): BuildView {
  const withInherited = copySetSnapshots(current, withViewState(edited));
  const baseStats = { ...BASE_STATS, ...GAME_STATS[current.game] };
  // The level in the automatic mode changes the stats, so it goes first.
  const recalculated = recalculate(
    withClassState(withInherited),
    baseStats,
    demoTree(current.game),
  );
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
function startBuild(state: MockState, imported: BuildView, name: string | null = null): BuildView {
  const build = withViewState(imported);
  state.onNewBuild();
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
    last_build_error: null,
    poe1: { game: "poe1", target_tree_version: TREE_VERSIONS.poe1, upstream_repo: UPSTREAM.poe1 },
    poe2: { game: "poe2", target_tree_version: TREE_VERSIONS.poe2, upstream_repo: UPSTREAM.poe2 },
  };
}

function importInto(state: MockState, input: string, target: ImportTarget): BuildImportSummary {
  const name = target === "active" ? state.history.activeName : null;
  if (target === "active" && name === null) {
    throw new Error("invalid input: the build has no saved file to import to");
  }
  let build = startBuild(state, importMockBuild(input, state.loaded), name);
  if (target === "active") {
    // Like upstream, the build keeps its file and is unsaved.
    state.history.cleanKey = "";
    build = withFlags(state.history, build);
    state.build = build;
  }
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

/** In-memory backend for a plain browser and tests. Rust owns the real XML and share code codec. */
function createMockClient(): IpcClient {
  const state: MockState = {
    activeGame: "poe1",
    build: undefined,
    dirs: new Map(),
    history: createHistory(),
    loaded: new Set(),
    onNewBuild: () => {
      // The compared builds do not exist yet at the first build.
    },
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
      edit,
      history: state.history,
      importBuild: (input) => importInto(state, input, "new"),
      loaded: state.loaded,
      onBuildReplaced: (clear) => {
        state.onNewBuild = clear;
      },
      recalculate: recalculateNext,
      refreshBuild: () => {
        state.build &&= withFlags(state.history, state.build);
      },
      requireBuild: treeTools.requireBuild,
      startBuild: (build, path) => startBuild(state, build, path),
    }),
    ...createSetMockCommands(edit),
    ...createSkillMockCommands(edit, { build: () => state.build, loaded: state.loaded }),
    ...createPassiveMockCommands({
      ...treeTools,
      keepChoice: (build) => {
        state.build = withFlags(state.history, build);
        return state.build;
      },
    }),
    ...createTimelessMockCommands(treeTools),
    newBuild: async (game) => startBuild(state, blankBuild(game, state.loaded.has(game))),
    compareItem: async (item, slot) =>
      runPreview((ctx) => compareItem(ctx.build, { item, slot }, ctx)),
    rankItems: async (stat, texts, slot) =>
      runPreview((ctx) => rankItems(ctx.build, { slot, stat, texts }, ctx)),
    previewConfigCheck: async (id, value) =>
      runPreview((ctx) => previewMockConfigCheck(ctx, id, value)),
    previewEquipItem: async (slot, rawText) =>
      runPreview((ctx) => previewItemDiff(ctx.build, { mode: "equip", rawText, slot }, ctx)),
    previewUpdateItemText: async (slot, rawText) =>
      runPreview((ctx) => previewItemDiff(ctx.build, { mode: "update", rawText, slot }, ctx)),
    getAppStatus: async () => statusOf(state),
    getBuildView: async () => state.build,
    getTreeViewportData: async (game) => (state.loaded.has(game) ? demoTree(game) : undefined),
    importBuild: async (input, target) => importInto(state, input, target),
    exportBuild: async () => exportOf(requireBuild(state)),
    removeConfigInput: async (name) => edit((build) => removeConfig(build, name)),
    setBuildHeader: async (input) => edit((build) => setHeader(build, input)),
    changeClass: async (input) => edit((build) => changeClass(build, input)),
    setSecondaryAscendancy: async (id) => edit((build) => ({ ...build, secondary_ascendancy: id })),
    setCharacterChoices: async (input) => edit((build) => setCharacterChoices(build, input)),
    setConfigInput: async (name, value) => edit((build) => setConfig(build, name, value)),
    setCustomModBlocks: async (blocks) => edit((build) => setCustomModBlocks(build, blocks)),
    updateNotes: async (notes) => edit((build) => ({ ...build, notes })),
    editParty: async (partyEdit) => edit((build) => editParty(build, partyEdit)),
    loadGameData: async (game, dir) => loadInto(state, game, dir),
    setViewState: async (change) => {
      state.build = withViewStateChange(state.history, requireBuild(state), change);
      return { is_dirty: state.build.is_dirty };
    },
    redoBuild: async () => stepBuild(state, "redo"),
    undoBuild: async () => stepBuild(state, "undo"),
    switchGame: async (game) => {
      if (state.build?.game !== game) {
        startBuild(state, blankBuild(game, state.loaded.has(game)));
      }
      return statusOf(state);
    },
  };
}

export { createMockClient };
