// Demo fixtures mirror the JSON that the Rust commands return, including null and field order.
/* oxlint-disable eslint/no-ternary, eslint/sort-keys, unicorn/no-null */

// Indexes, zero, one, and geometry or format values read clearer as literals.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The mock implements the async IpcClient interface without waiting.
/* oxlint-disable typescript/require-await */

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
  exportOf,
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
  markClean,
  recordEdit,
  saveBuild,
  savedBuild,
  savedNames,
  stepHistory,
  validSavedName,
  withFlags,
} from "./mock-saved";
import { buildForTarget, createSkillMockCommands, mockInspectCalcs } from "./mock-build/skills";
import {
  previewItemDiff,
  previewNodeDiff,
  previewNodesAllocation,
  recalculate,
  setMasteryEffect,
} from "./mock-stats";
import { createItemMockCommands } from "./mock-build/items";
import { createNativeMockCommands } from "./mock-build/native";
import { createSetMockCommands } from "./mock-build/sets";
import { demoStatBreakdown } from "./mock-build/breakdown";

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

/** Applies an edit to the active build, recalculates it, and returns the new view. */
function applyEdit(state: MockState, edit: (build: BuildView) => BuildView): BuildView {
  const current = requireBuild(state);
  const baseStats = { ...BASE_STATS, ...GAME_STATS[current.game] };
  const next = recalculate(edit(current), baseStats, demoTree(current.game));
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
  const text = input.trim();
  const minimumShareCodeLength = 16;
  if (!text.startsWith("<") && text.length < minimumShareCodeLength) {
    throw new Error("input is not build XML or a share code");
  }
  const game: Game = text.startsWith("<PathOfBuilding2") ? "poe2" : "poe1";
  const build = startBuild(state, demoBuild(game, state.loaded.has(game)));
  const { class_name, ascend_class_name, level, evaluated, stats, warnings } = build;
  return { ascend_class_name, class_name, evaluated, game, level, stats, warnings };
}

function loadInto(state: MockState, game: Game, dir: string): AppStatus {
  if (dir.trim() === "") {
    throw new Error("data directory is empty");
  }
  state.loaded.add(game);
  state.dirs.set(game, dir.trim());
  if (state.build?.game === game) {
    const next = demoBuild(game, true);
    clearHistory(state.history);
    markClean(state.history, next, state.history.activeName);
    state.build = withFlags(state.history, next);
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

/**
 * In-memory backend for a plain browser and for tests. It returns demo data and does not parse
 * builds: input that starts with `<PathOfBuilding2` selects PoE 2, any other valid input PoE 1.
 */
function createMockClient(): IpcClient {
  const state: MockState = {
    activeGame: "poe1",
    build: undefined,
    dirs: new Map(),
    history: createHistory(),
    loaded: new Set(),
  };
  function edit(fn: (build: BuildView) => BuildView): BuildView {
    return applyEdit(state, fn);
  }
  return {
    isMock: true,
    ...createItemMockCommands(edit, {
      loadedContext: () => loadedPreviewContext(state),
      recalculate,
    }),
    ...createNativeMockCommands({
      activeGame: () => state.build?.game ?? state.activeGame,
      history: state.history,
      importBuild: (input) => importInto(state, input),
      loaded: state.loaded,
      requireBuild: () => requireBuild(state),
    }),
    ...createSetMockCommands(edit),
    ...createSkillMockCommands((fn) => applyEdit(state, fn)),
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
    previewNodesAllocation: async (nodeIds, weaponSet) => {
      const { baseStats, build, tree } = loadedPreviewContext(state);
      return previewNodesAllocation(build, nodeIds, { baseStats, tree, weaponSet });
    },
    previewEquipItem: async (slot, rawText) => {
      const { baseStats, build, tree } = loadedPreviewContext(state);
      return previewItemDiff(build, { mode: "equip", rawText, slot }, { baseStats, tree });
    },
    previewUpdateItemText: async (slot, rawText) => {
      const { baseStats, build, tree } = loadedPreviewContext(state);
      return previewItemDiff(build, { mode: "update", rawText, slot }, { baseStats, tree });
    },
    getAppStatus: async () => statusOf(state),
    getBuildView: async () => state.build,
    getStatBreakdown: async (stat, target) =>
      demoStatBreakdown(buildForTarget(state.build, state.loaded, target), state.loaded, stat),
    getTreeViewportData: async (game) => (state.loaded.has(game) ? demoTree(game) : undefined),
    importBuild: async (input) => importInto(state, input),
    inspectCalcs: async (target) => mockInspectCalcs(state.build, state.loaded, target),
    exportBuild: async () => exportOf(requireBuild(state)),
    previewNodeToggle: async (nodeId, weaponSet) => {
      const { baseStats, build, tree } = loadedPreviewContext(state);
      return previewNodeDiff(build, nodeId, { baseStats, tree, weaponSet });
    },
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
    switchGame: async (game) => {
      state.activeGame = game;
      return statusOf(state);
    },
  };
}

export { createMockClient };
