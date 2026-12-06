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
  addGem,
  addSkillGroup,
  exportOf,
  removeGem,
  removeSkillGroup,
  setCharacterChoices,
  setConfig,
  setGemSkillPart,
  setHeader,
  setImbuedSupport,
  setMainSocketGroup,
  setSkillGroupFullDps,
  toggleGem,
  toggleGroup,
  updateGem,
  updateSkillGroup,
} from "./mock-edits";
import {
  allocateNodes,
  previewNodeDiff,
  previewNodesAllocation,
  recalculate,
  setMasteryEffect,
  toggleNode,
} from "./mock-stats";
import {
  clearHistory,
  createHistory,
  deleteSavedBuild,
  recordEdit,
  saveBuild,
  savedBuild,
  savedNames,
  stepHistory,
  withFlags,
} from "./mock-saved";
import { equipCustomItem, toggleFlask, unequipSlot, updateItemText } from "./mock-build/items";
import { mockBaseItems, mockUniques } from "./mock-build/base-items";
import {
  setActiveConfigSet,
  setActiveItemSet,
  setActiveSkillSet,
  setActiveSpec,
  setWeaponSwap,
} from "./mock-build/sets";
import { mockGems } from "./mock-build/gems";
import { setTreeJewel } from "./mock-build/jewels";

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
  if (JSON.stringify(withFlags(state.history, next)) === JSON.stringify(current)) {
    // An edit that changes nothing is not an undo step.
    return current;
  }
  recordEdit(state.history, current);
  state.build = withFlags(state.history, next);
  return state.build;
}

/** Makes `build` the active build of its game, with a clean history. */
function startBuild(state: MockState, build: BuildView): BuildView {
  clearHistory(state.history);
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
    state.build = demoBuild(game, true);
    clearHistory(state.history);
  }
  return statusOf(state);
}

type SkillMockCommands = Pick<
  IpcClient,
  | "addGem"
  | "addSkillGroup"
  | "removeGem"
  | "removeSkillGroup"
  | "setGemSkillPart"
  | "setImbuedSupport"
  | "setMainSocketGroup"
  | "setSkillGroupFullDps"
  | "toggleGem"
  | "toggleSkillGroup"
  | "updateGem"
  | "updateSkillGroup"
>;

function createSkillMockCommands(state: MockState): SkillMockCommands {
  return {
    addGem: async (input) => applyEdit(state, (build) => addGem(build, input)),
    addSkillGroup: async (label, slot) =>
      applyEdit(state, (build) => addSkillGroup(build, label, slot)),
    removeGem: async (groupIndex, gemIndex) =>
      applyEdit(state, (build) => removeGem(build, groupIndex, gemIndex)),
    removeSkillGroup: async (groupIndex) =>
      applyEdit(state, (build) => removeSkillGroup(build, groupIndex)),
    setGemSkillPart: async (groupIndex, gemIndex, skillPart) =>
      applyEdit(state, (build) => setGemSkillPart(build, [groupIndex, gemIndex], skillPart)),
    setImbuedSupport: async (groupIndex, imbuedSupport) =>
      applyEdit(state, (build) => setImbuedSupport(build, groupIndex, imbuedSupport)),
    setMainSocketGroup: async (mainSocketGroup) =>
      applyEdit(state, (build) => setMainSocketGroup(build, mainSocketGroup)),
    setSkillGroupFullDps: async (groupIndex, includeInFullDps) =>
      applyEdit(state, (build) => setSkillGroupFullDps(build, groupIndex, includeInFullDps)),
    toggleGem: async (groupIndex, gemIndex) =>
      applyEdit(state, (build) => toggleGem(build, groupIndex, gemIndex)),
    toggleSkillGroup: async (groupIndex) =>
      applyEdit(state, (build) => toggleGroup(build, groupIndex)),
    updateGem: async (input) => applyEdit(state, (build) => updateGem(build, input)),
    updateSkillGroup: async (input) => applyEdit(state, (build) => updateSkillGroup(build, input)),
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
  return {
    isMock: true,
    ...createSkillMockCommands(state),
    allocatePassiveNodes: async (nodeIds) =>
      applyEdit(state, (build) => allocateNodes(build, nodeIds)),
    newBuild: async (game) => startBuild(state, blankBuild(game, state.loaded.has(game))),
    previewNodesAllocation: async (nodeIds) => {
      const build = requireBuild(state);
      if (!state.loaded.has(build.game)) {
        throw new Error(`no game data loaded for ${build.game}`);
      }
      return previewNodesAllocation(build, nodeIds, { ...BASE_STATS, ...GAME_STATS[build.game] });
    },
    equipCustomItem: async (slot, rawText) =>
      applyEdit(state, (build) => equipCustomItem(build, slot, rawText)),
    getAppStatus: async () => statusOf(state),
    getBuildView: async () => state.build,
    getTreeViewportData: async (game) => (state.loaded.has(game) ? demoTree(game) : undefined),
    importBuild: async (input) => importInto(state, input),
    listBaseItems: async (game) => (state.loaded.has(game) ? mockBaseItems(game) : []),
    listUniques: async (game) => (state.loaded.has(game) ? mockUniques(game) : []),
    listGems: async (game) => (state.loaded.has(game) ? mockGems(game) : []),
    exportBuild: async () => exportOf(requireBuild(state)),
    previewNodeToggle: async (nodeId) => {
      const build = requireBuild(state);
      if (!state.loaded.has(build.game)) {
        throw new Error(`no game data loaded for ${build.game}`);
      }
      return previewNodeDiff(build, nodeId, {
        baseStats: { ...BASE_STATS, ...GAME_STATS[build.game] },
        tree: demoTree(build.game),
      });
    },
    setActiveConfigSet: async (setId) =>
      applyEdit(state, (build) => setActiveConfigSet(build, setId)),
    setActiveItemSet: async (setId) => applyEdit(state, (build) => setActiveItemSet(build, setId)),
    setActiveSkillSet: async (setId) =>
      applyEdit(state, (build) => setActiveSkillSet(build, setId)),
    setActiveSpec: async (specIndex) =>
      applyEdit(state, (build) => setActiveSpec(build, specIndex)),
    setWeaponSwap: async (useSecond) =>
      applyEdit(state, (build) => setWeaponSwap(build, useSecond)),
    setBuildHeader: async (input) => applyEdit(state, (build) => setHeader(build, input)),
    setCharacterChoices: async (input) =>
      applyEdit(state, (build) => setCharacterChoices(build, input)),
    setConfigInput: async (name, value) =>
      applyEdit(state, (build) => setConfig(build, name, value)),
    setMasteryEffect: async (nodeId, effectId) =>
      applyEdit(state, (build) =>
        setMasteryEffect(build, { effectId, nodeId }, demoTree(build.game)),
      ),
    setTreeJewel: async (nodeId, itemId) =>
      applyEdit(state, (build) => setTreeJewel(build, nodeId, itemId)),
    toggleFlask: async (slot) => applyEdit(state, (build) => toggleFlask(build, slot)),
    togglePassiveNode: async (nodeId) =>
      applyEdit(state, (build) => toggleNode(build, nodeId, demoTree(build.game))),
    updateItemText: async (slot, rawText) =>
      applyEdit(state, (build) => updateItemText(build, slot, rawText)),
    unequipSlot: async (slot) => applyEdit(state, (build) => unequipSlot(build, slot)),
    updateNotes: async (notes) => applyEdit(state, (build) => ({ ...build, notes })),
    loadGameData: async (game, dir) => loadInto(state, game, dir),
    deleteSavedBuild: async (name) => deleteSavedBuild(state.history, name),
    listSavedBuilds: async () => savedNames(state.history),
    loadSavedBuild: async (name) => startBuild(state, savedBuild(state.history, name)),
    redoBuild: async () => stepBuild(state, "redo"),
    saveBuild: async (name) => saveBuild(state.history, requireBuild(state), name),
    undoBuild: async () => stepBuild(state, "undo"),
    switchGame: async (game) => {
      // The build and its history stay as they are.
      state.activeGame = game;
      return statusOf(state);
    },
  };
}

export { createMockClient };
