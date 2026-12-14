// The mock implements the async IpcClient interface without waiting.
/* oxlint-disable typescript/require-await */

// Demo fixtures mirror the JSON that the Rust commands return, including null and field order.
/* oxlint-disable eslint/no-ternary, eslint/sort-keys, unicorn/no-null */

// Demo levels, requirements, and stat values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// BuildView objects and mock callbacks are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, Game, GemOption, IpcClient } from "../types";
import {
  EMPTY_MONSTER_CATALOG,
  mockMonsters,
  setMonsterLibrary,
  updateSkillChoices,
} from "./gems/choices";
import type {
  GemEffectTooltip,
  GemRequirements,
  GemTooltip,
  GemTooltipRequest,
} from "../types/gems";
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
import { mockOptimiseSockets } from "./gems/sockets";

/** Sample requirements. A support needs half of the attribute, like `PoE` 1 upstream. */
function mockRequirements(gem: GemOption, level: number): GemRequirements {
  const factor = Number(gem.color !== "none") * (gem.is_support ? 0.5 : 1);
  const attribute = Math.round(level * 7.75 * factor);
  return {
    level: Math.min(100, Math.round(level * 3.5)),
    str: Number(gem.color === "str") * attribute,
    dex: Number(gem.color === "dex") * attribute,
    int: Number(gem.color === "int") * attribute,
  };
}

const EMPTY_EFFECT: Omit<GemEffectTooltip, "is_support" | "name" | "skill_id"> = {
  cost_multiplier: null,
  costs: [],
  reservations: [],
  cast_time_secs: null,
  attack_speed_percent: null,
  attack_time_secs: null,
  attack_damage_percent: null,
  cooldown_secs: null,
  stored_uses: null,
  crit_chance: null,
  damage_effectiveness_percent: null,
  quality_stats: [],
  stat_sets: [],
};

/** A `PoE` 2 persistent buff reserves flat Spirit. A `PoE` 1 aura reserves a Mana percentage. */
function reservationFields(gem: GemOption): Partial<GemEffectTooltip> {
  if (gem.tags.includes("persistent")) {
    return { reservations: [{ resource: "Spirit", amount: 30, percent: false }] };
  }
  return { reservations: [{ resource: "Mana", amount: 50, percent: true }] };
}

/** Sample effect fields by gem kind: support, aura or buff, attack, or spell. */
function kindFields(gem: GemOption, level: number): Partial<GemEffectTooltip> {
  if (gem.is_support) {
    return { cost_multiplier: 130 };
  }
  if (gem.tags.includes("aura") || gem.tags.includes("persistent")) {
    return reservationFields(gem);
  }
  const costs = [{ resource: "Mana", amount: 6 + level }];
  if (gem.tags.includes("attack")) {
    return { attack_damage_percent: 150, attack_speed_percent: 100, costs };
  }
  const damage = [
    { stat: "spell_minimum_base_fire_damage", value: level * 6 },
    { stat: "spell_maximum_base_fire_damage", value: level * 9 },
  ];
  return {
    cast_time_secs: 0.75,
    costs,
    crit_chance: 6,
    damage_effectiveness_percent: 240,
    stat_sets: [{ label: null, stats: damage }],
  };
}

function mockEffect(gem: GemOption, request: GemTooltipRequest): GemEffectTooltip {
  const quality = Math.trunc(request.quality * 0.5);
  return {
    ...EMPTY_EFFECT,
    skill_id: gem.skill_id,
    name: gem.name,
    is_support: gem.is_support,
    quality_stats: quality === 0 ? [] : [{ stat: "base_skill_area_of_effect_+%", value: quality }],
    ...kindFields(gem, request.level),
  };
}

/** Sample tooltip of a sample gem. Errors like the Rust command without data or a match. */
function mockGemTooltip(loaded: ReadonlySet<Game>, request: GemTooltipRequest): GemTooltip {
  if (!loaded.has(request.game)) {
    throw new Error(`no game data loaded for ${request.game}`);
  }
  const gem = findMockGem(request.game, request);
  if (gem === undefined) {
    throw new Error(`not found: gem '${request.nameSpec}'`);
  }
  return {
    name: gem.name,
    gem_id: gem.gem_id,
    skill_id: gem.skill_id,
    color: gem.color,
    is_support: gem.is_support,
    tags: gem.tags.toSorted(),
    level: request.level,
    max_level: 20,
    quality: request.quality,
    requirements: mockRequirements(gem, request.level),
    state: null,
    effects: [mockEffect(gem, request)],
  };
}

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
