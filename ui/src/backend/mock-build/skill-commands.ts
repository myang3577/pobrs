// The mock implements the async IpcClient interface without waiting.
/* oxlint-disable typescript/require-await */

// Demo fixtures mirror the JSON that the Rust commands return, including null and field order.
/* oxlint-disable eslint/no-ternary, eslint/sort-keys, unicorn/no-null */

// Demo levels, requirements, and stat values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// BuildView objects and mock callbacks are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, Game, GemOption, IpcClient, SkillGroupView } from "../types";
import type {
  GemEffectTooltip,
  GemRequirements,
  GemTooltip,
  GemTooltipRequest,
  SkillGroupPaste,
} from "../types/gems";
import {
  addGem,
  addSkillGroup,
  removeGem,
  removeSkillGroup,
  setGemSkillPart,
  setImbuedSupport,
  setMainSocketGroup,
  setSkillGroupFullDps,
  toggleGem,
  toggleGroup,
  updateGem,
  updateSkillGroup,
} from "../mock-edits";
import { buildForTarget, mockInspectCalcs, updateCalcsSkillChoices } from "./skills";
import { mockActiveSkills, mockWeaponSets, updateGroup } from "./skill-groups";
import { mockMonsters, setMonsterLibrary, updateSkillChoices } from "./gems/choices";
import { demoStatBreakdown } from "./breakdown";
import { findMockGem } from "./gems";

function requireGroupIndex(build: BuildView, groupIndex: number): void {
  if (build.skills[groupIndex] === undefined) {
    throw new Error(`not found: skill group ${groupIndex}`);
  }
}

/** The 0-based main group index after a move, like upstream `SkillListControl:OnOrderChange`. */
function movedMainIndex(main: number, from: number, to: number): number {
  if (main === from) {
    return to;
  }
  if (from < main && main <= to) {
    return main - 1;
  }
  if (to <= main && main < from) {
    return main + 1;
  }
  return main;
}

function moveSkillGroup(build: BuildView, fromIndex: number, toIndex: number): BuildView {
  requireGroupIndex(build, fromIndex);
  requireGroupIndex(build, toIndex);
  const skills = build.skills.filter((_group, index) => index !== fromIndex);
  skills.splice(toIndex, 0, ...build.skills.slice(fromIndex, fromIndex + 1));
  const main = movedMainIndex(build.main_socket_group - 1, fromIndex, toIndex);
  return { ...build, main_socket_group: main + 1, skills };
}

/** Inserts a copy after the group. The copy has no item source and no imbued support. */
function duplicateSkillGroup(build: BuildView, groupIndex: number): BuildView {
  const group = build.skills[groupIndex];
  if (group === undefined) {
    throw new Error(`not found: skill group ${groupIndex}`);
  }
  const copy: SkillGroupView = { ...group, imbued_support: null, source: null };
  const skills = build.skills.toSpliced(groupIndex + 1, 0, copy);
  const shift = Number(build.main_socket_group - 1 > groupIndex);
  return { ...build, main_socket_group: build.main_socket_group + shift, skills };
}

/** Appends the pasted group like upstream `PasteSocketGroup`. */
function pasteSkillGroup(build: BuildView, paste: SkillGroupPaste): BuildView {
  if (paste.gems.length === 0) {
    throw new Error("pasted skill group has no gems");
  }
  const groupIndex = build.skills.length;
  let withGems = addSkillGroup(build, paste.label ?? null, paste.slot ?? null);
  for (const gem of paste.gems) {
    withGems = addGem(withGems, {
      groupIndex,
      nameSpec: gem.name_spec,
      ...(gem.gem_id !== undefined && gem.gem_id !== null && { gemId: gem.gem_id }),
      ...(gem.skill_id !== undefined && gem.skill_id !== null && { skillId: gem.skill_id }),
      level: gem.level,
      quality: gem.quality,
    });
  }
  return updateGroup(withGems, groupIndex, (group) => {
    const gems = group.gems.map((gem, index) => ({
      ...gem,
      count: Math.max(1, paste.gems[index]?.count ?? 1),
      enabled: paste.gems[index]?.enabled ?? true,
    }));
    return {
      ...group,
      ...mockActiveSkills(gems),
      enabled: paste.enabled,
      gems,
      include_in_full_dps: paste.include_in_full_dps,
      weapon_sets: mockWeaponSets(build.game, paste.weapon_sets),
    };
  });
}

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
  | "addSkillGroup"
  | "duplicateSkillGroup"
  | "getGemTooltip"
  | "getStatBreakdown"
  | "inspectCalcs"
  | "listMonsters"
  | "moveSkillGroup"
  | "pasteSkillGroup"
  | "removeGem"
  | "removeSkillGroup"
  | "setGemSkillPart"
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

/**
 * The skill group, gem, gem tooltip, and skill target calculation commands of the mock backend.
 * `edit` applies and records an edit.
 */
function createSkillMockCommands(
  edit: (fn: (build: BuildView) => BuildView) => BuildView,
  { build: currentBuild, loaded }: SkillMockContext,
): SkillMockCommands {
  return {
    getStatBreakdown: async (stat, target) =>
      demoStatBreakdown(buildForTarget(currentBuild(), loaded, target), loaded, stat),
    inspectCalcs: async (target) => mockInspectCalcs(currentBuild(), loaded, target),
    addGem: async (input) => edit((build) => addGem(build, input)),
    addSkillGroup: async (label, slot) => edit((build) => addSkillGroup(build, label, slot)),
    duplicateSkillGroup: async (groupIndex) =>
      edit((build) => duplicateSkillGroup(build, groupIndex)),
    getGemTooltip: async (request) => mockGemTooltip(loaded, request),
    listMonsters: async (game, library) => (loaded.has(game) ? mockMonsters(library) : []),
    moveSkillGroup: async (fromIndex, toIndex) =>
      edit((build) => moveSkillGroup(build, fromIndex, toIndex)),
    pasteSkillGroup: async (paste) => edit((build) => pasteSkillGroup(build, paste)),
    removeGem: async (groupIndex, gemIndex) =>
      edit((build) => removeGem(build, groupIndex, gemIndex)),
    removeSkillGroup: async (groupIndex) => edit((build) => removeSkillGroup(build, groupIndex)),
    setGemSkillPart: async (groupIndex, gemIndex, skillPart) =>
      edit((build) => setGemSkillPart(build, [groupIndex, gemIndex], skillPart)),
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
