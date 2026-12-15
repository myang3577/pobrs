// The mock implements the async IpcClient interface without waiting.
/* oxlint-disable typescript/require-await */

// Demo fixtures mirror the JSON that the Rust commands return, including null and field order.
/* oxlint-disable eslint/no-ternary, eslint/sort-keys */

// Demo levels, requirements, and stat values read clearer as literals.

// BuildView objects and mock callbacks are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, Game, IpcClient } from "../types";
import {
  EMPTY_MONSTER_CATALOG,
  mockMonsters,
  setMonsterLibrary,
  updateSkillChoices,
} from "./gems/choices";
import {
  addGem,
  addSkillGroup,
  removeGem,
  removeSkillGroup,
  replaceGem,
  setImbuedSupport,
  setMainSocketGroup,
  setSkillGroupFullDps,
  toggleGem,
  toggleGroup,
  updateGem,
  updateSkillGroup,
} from "../mock-edits";
import {
  buildForTarget,
  mockInspectCalcs,
  mockSidebarBreakdown,
  updateCalcsSkillChoices,
  withCellBreakdown,
} from "./skills";
import { findMockGem, mockSkillEditPreview } from "./gems";
import {
  mockDefaultGemLevel,
  mockGemStates,
  removeAllSkillGroups,
  setGemOptions,
} from "./gems/options";
import { moveSkillGroup, pasteSkillGroup } from "./gems/groups";
import { demoStatBreakdown } from "./stats/breakdown";
import { mockGemTooltip } from "./gems/tooltip";
import { mockOptimiseSockets } from "./gems/sockets";

type SkillMockCommands = Pick<
  IpcClient,
  | "addGem"
  | "replaceGem"
  | "addSkillGroup"
  | "getChosenGemLevel"
  | "getGemTooltip"
  | "getSkillGroupGemStates"
  | "getSidebarBreakdown"
  | "getStatBreakdown"
  | "inspectCalcs"
  | "listMonsters"
  | "moveSkillGroup"
  | "optimiseSockets"
  | "pasteSkillGroup"
  | "previewSkillEdit"
  | "removeAllSkillGroups"
  | "removeGem"
  | "removeSkillGroup"
  | "setGemOptions"
  | "setImbuedSupport"
  | "setMainSocketGroup"
  | "setMonsterLibrary"
  | "setSkillGroupFullDps"
  | "toggleGem"
  | "toggleSkillGroup"
  | "updateCalcsSkillChoices"
  | "updateGem"
  | "updateMainSkillChoices"
  | "updateSkillGroup"
>;

interface SkillMockContext {
  /** The active build, if any. */
  readonly build: () => BuildView | undefined;
  /** The games with loaded data. */
  readonly loaded: ReadonlySet<Game>;
}

/** The active build. A preview needs one. */
function previewBuild(build: BuildView | undefined): BuildView {
  if (build === undefined) {
    throw new Error("no build is imported");
  }
  return build;
}

/** Mirrors desktop `get_chosen_gem_level`. */
function chosenGemLevel(build: BuildView, gemId: string): number {
  const gem = findMockGem(build.game, { gemId, nameSpec: "" });
  if (gem === undefined) {
    throw new Error(`invalid input: unknown gem ${gemId}`);
  }
  return mockDefaultGemLevel(build, gem);
}

/**
 * The skill group, gem, gem tooltip, and skill target calculation commands of the mock backend.
 * `edit` applies and records an edit.
 */
function createSkillMockCommands(
  edit: (fn: (build: BuildView) => BuildView) => BuildView,
  { build: currentBuild, loaded }: SkillMockContext,
): SkillMockCommands {
  return {
    getSidebarBreakdown: async (key) => mockSidebarBreakdown(currentBuild(), loaded, key),
    getStatBreakdown: async (stat, target) =>
      demoStatBreakdown(buildForTarget(currentBuild(), loaded, target), loaded, stat),
    inspectCalcs: async (target, cell) =>
      withCellBreakdown(currentBuild(), mockInspectCalcs(currentBuild(), loaded, target), cell),
    addGem: async (input) => edit((build) => addGem(build, input)),
    addSkillGroup: async (label, slot) => edit((build) => addSkillGroup(build, label, slot)),
    getChosenGemLevel: async (gemId) => chosenGemLevel(previewBuild(currentBuild()), gemId),
    getGemTooltip: async (request) => mockGemTooltip(loaded, request),
    getSkillGroupGemStates: async (groupIndex) => mockGemStates(currentBuild(), groupIndex),
    listMonsters: async (game, library) =>
      loaded.has(game) ? mockMonsters(game, library) : EMPTY_MONSTER_CATALOG,
    moveSkillGroup: async (fromIndex, toIndex) =>
      edit((build) => moveSkillGroup(build, fromIndex, toIndex)),
    // The mock items have no socket model, so the mock keeps the build.
    optimiseSockets: async (groupIndex) => edit((build) => mockOptimiseSockets(build, groupIndex)),
    pasteSkillGroup: async (paste) => edit((build) => pasteSkillGroup(build, paste)),
    previewSkillEdit: async (skillEdit) =>
      mockSkillEditPreview(previewBuild(currentBuild()), skillEdit),
    removeAllSkillGroups: async () => edit(removeAllSkillGroups),
    removeGem: async (groupIndex, gemIndex) =>
      edit((build) => removeGem(build, groupIndex, gemIndex)),
    replaceGem: async (input) => edit((build) => replaceGem(build, input)),
    removeSkillGroup: async (groupIndex) => edit((build) => removeSkillGroup(build, groupIndex)),
    setGemOptions: async (options) => edit((build) => setGemOptions(build, options)),
    setImbuedSupport: async (groupIndex, imbuedSupport) =>
      edit((build) => setImbuedSupport(build, groupIndex, imbuedSupport)),
    setMainSocketGroup: async (mainSocketGroup) =>
      edit((build) => setMainSocketGroup(build, mainSocketGroup)),
    setMonsterLibrary: async (library, ids) =>
      edit((build) => setMonsterLibrary(build, library, ids)),
    setSkillGroupFullDps: async (groupIndex, includeInFullDps) =>
      edit((build) => setSkillGroupFullDps(build, groupIndex, includeInFullDps)),
    toggleGem: async (groupIndex, gemIndex) =>
      edit((build) => toggleGem(build, groupIndex, gemIndex)),
    toggleSkillGroup: async (groupIndex) => edit((build) => toggleGroup(build, groupIndex)),
    updateCalcsSkillChoices: async (input) =>
      edit((build) => updateCalcsSkillChoices(build, input)),
    updateGem: async (input) => edit((build) => updateGem(build, input)),
    updateMainSkillChoices: async (choices) => edit((build) => updateSkillChoices(build, choices)),
    updateSkillGroup: async (input) => edit((build) => updateSkillGroup(build, input)),
  };
}

export { createSkillMockCommands };
export { withGrantedGroups } from "./gems/granted-groups";
export { withOptimiseSockets } from "./gems/sockets";
