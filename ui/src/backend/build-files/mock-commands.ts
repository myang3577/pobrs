// Mock implementations of the saved build, build file, and build link commands.
/* oxlint-disable eslint/no-ternary, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types, typescript/require-await */

import { BASE_STATS, GAME_STATS, demoTree } from "../mock-demo";
import type {
  BuildFileCommands,
  BuildImportSummary,
  BuildView,
  Game,
  PickRequest,
  SavedBuildList,
} from "../types";
import { createBuildPlannerMocks, createBuildPlannerNoteMocks } from "./mock-planner";
import { moveSaved, newPath, saveBuild, savedBuild, savedList } from "./mock-store";
import { GAME_LABELS } from "../../shared/game-labels";
import type { MockHistory } from "./mock-history";
import type { SharedItemMockContext } from "./mock-shared";
import { createMockLinkCommands } from "./mock-links";
import { createSharedItemMocks } from "./mock-shared";
import { diffBuilds } from "../mock-build/sets";
import { recalculate } from "../mock-stats";

interface BuildFileMockContext extends SharedItemMockContext {
  /** The game of the active build, or the active game when no build is imported. */
  readonly activeGame: () => Game;
  readonly history: MockHistory;
  readonly loaded: ReadonlySet<Game>;
  readonly importBuild: (input: string) => BuildImportSummary;
  /** Makes a saved build the active build. */
  readonly startBuild: (build: BuildView, path: string) => BuildView;
  /** Updates the saved name and the dirty state of the active build. */
  readonly refreshBuild: () => void;
}

function mockPickPath(request: PickRequest): string {
  if (request.kind === "directory") {
    return request.title.includes("PoE 2") ? "/mock/poe2-data" : "/mock/poe1-data";
  }
  if (request.kind === "open-xml") {
    return "/mock/build.xml";
  }
  return "/mock/export.xml";
}

/** Calculates a build to compare with the active build. `name` names it in errors. */
function evaluateToCompare(
  context: Pick<BuildFileMockContext, "activeGame" | "loaded">,
  name: string,
  saved: BuildView,
): BuildView {
  if (saved.game !== context.activeGame()) {
    throw new Error(`${name} is a ${GAME_LABELS[saved.game]} build. Switch game to compare.`);
  }
  if (!context.loaded.has(saved.game)) {
    throw new Error(`load ${GAME_LABELS[saved.game]} game data to compare`);
  }
  const evaluated = saved.evaluated
    ? saved
    : recalculate(
        { ...saved, evaluated: true },
        { ...BASE_STATS, ...GAME_STATS[saved.game] },
        demoTree(saved.game),
      );
  return {
    ...evaluated,
    active_build_name: null,
    can_redo: false,
    can_undo: false,
    is_dirty: false,
  };
}

function evaluateSaved(context: BuildFileMockContext, name: string): BuildView {
  return evaluateToCompare(context, name, savedBuild(context.history, name));
}

/** The commands of build files. `native.ts` adds `evaluateBuildInput`, which parses mock builds. */
function createBuildFileMockCommands(
  context: BuildFileMockContext,
): Omit<BuildFileCommands, "evaluateBuildInput"> {
  const { history } = context;
  /** Runs a change of the saved builds and returns the new list. */
  function changed(change: () => void): SavedBuildList {
    change();
    context.refreshBuild();
    return savedList(history);
  }
  return {
    ...createMockLinkCommands(),
    ...createSharedItemMocks(context),
    ...createBuildPlannerMocks(context.requireBuild),
    ...createBuildPlannerNoteMocks(context),
    closeApp: async () => {
      // A browser tab has no app to quit.
    },
    compareSavedBuild: async (name) => {
      const active = context.requireBuild();
      return diffBuilds(active, evaluateSaved(context, name));
    },
    copySaved: async (kind, from, to) =>
      changed(() => {
        moveSaved(history, { from, keep: true, kind, to });
      }),
    createSavedFolder: async (path) =>
      changed(() => {
        history.folders.add(newPath(history, "folder", path));
      }),
    deleteSaved: async (kind, path) =>
      changed(() => {
        moveSaved(history, { from: path, keep: false, kind });
      }),
    evaluateSavedBuild: async (name) => evaluateSaved(context, name),
    exportBuildFile: async (path) => {
      context.requireBuild();
      if (path.trim() === "") {
        throw new Error("export path is empty");
      }
    },
    importBuildFile: async (path) => {
      if (path.trim() === "") {
        throw new Error("import path is empty");
      }
      const xml = path.toLowerCase().includes("poe2") ? "<PathOfBuilding2/>" : "<PathOfBuilding/>";
      return context.importBuild(xml);
    },
    listSavedBuilds: async () => savedList(history),
    loadSavedBuild: async (path) => context.startBuild(savedBuild(history, path), path),
    pickPath: async (request: PickRequest) => mockPickPath(request),
    renameSaved: async (kind, from, to) =>
      changed(() => {
        moveSaved(history, { from, keep: false, kind, to });
      }),
    saveBuild: async (path) =>
      changed(() => {
        saveBuild(history, context.requireBuild(), path);
      }),
  };
}

export { createBuildFileMockCommands, evaluateToCompare };
export type { BuildFileMockContext };
