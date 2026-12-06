// Mock implementations of native picker, build-file, and saved-build compare commands.
/* oxlint-disable eslint/no-ternary, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types, typescript/require-await */

import { BASE_STATS, GAME_STATS, demoTree } from "../mock-demo";
import type { BuildImportSummary, BuildView, Game, IpcClient, PickRequest } from "../types";
import { mockBaseItems, mockUniques } from "./base-items";
import { GAME_LABELS } from "../../game-labels";
import type { MockHistory } from "../mock-saved";
import { mockGems } from "./gems";
import { mockRunes } from "./item-controls";
import { recalculate } from "../mock-stats";
import { savedBuild } from "../mock-saved";

type NativeMockCommands = Pick<
  IpcClient,
  | "evaluateSavedBuild"
  | "exportBuildFile"
  | "importBuildFile"
  | "listBaseItems"
  | "listGems"
  | "listRunes"
  | "listUniques"
  | "pickPath"
>;

interface NativeMockContext {
  readonly history: MockHistory;
  readonly loaded: ReadonlySet<Game>;
  readonly requireBuild: () => BuildView;
  readonly importBuild: (input: string) => BuildImportSummary;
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

function evaluateSaved(context: NativeMockContext, name: string): BuildView {
  const saved = savedBuild(context.history, name);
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

function createNativeMockCommands(context: NativeMockContext): NativeMockCommands {
  return {
    evaluateSavedBuild: async (name: string) => evaluateSaved(context, name),
    exportBuildFile: async (path: string) => {
      context.requireBuild();
      if (path.trim() === "") {
        throw new Error("export path is empty");
      }
    },
    importBuildFile: async (path: string) => {
      if (path.trim() === "") {
        throw new Error("import path is empty");
      }
      const xml = path.toLowerCase().includes("poe2") ? "<PathOfBuilding2/>" : "<PathOfBuilding/>";
      return context.importBuild(xml);
    },
    listBaseItems: async (game: Game) => (context.loaded.has(game) ? mockBaseItems(game) : []),
    listGems: async (game: Game) => (context.loaded.has(game) ? mockGems(game) : []),
    listRunes: async (game: Game) => (context.loaded.has(game) ? mockRunes(game) : []),
    listUniques: async (game: Game) => (context.loaded.has(game) ? mockUniques(game) : []),
    pickPath: async (request: PickRequest) => mockPickPath(request),
  };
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

export { createNativeMockCommands };
export type { SkillMockCommands };
