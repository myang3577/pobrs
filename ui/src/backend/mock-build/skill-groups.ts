// Null values mirror Rust Option<T> IPC parameters; count limits read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { BuildView, Game, GemView, SkillGroupView, UpdateSkillGroupInput } from "../types";
import type { GroupWeaponSets, SkillWeaponSets } from "../types/gems";

const VAAL_PREFIX = "Vaal ";

interface ActiveGemEntry {
  readonly gemIndex: number;
  readonly name: string;
  readonly partCount: number;
}

function activeEntriesForGem(gem: GemView, index: number): readonly ActiveGemEntry[] {
  if (!gem.enabled || gem.is_support) {
    return [];
  }
  if (gem.name_spec.startsWith(VAAL_PREFIX)) {
    return [
      { gemIndex: index, name: gem.name_spec, partCount: gem.part_count },
      { gemIndex: index, name: gem.name_spec.slice(VAAL_PREFIX.length), partCount: gem.part_count },
    ];
  }
  return [{ gemIndex: index, name: gem.name_spec, partCount: gem.part_count }];
}

/**
 * Computes ordered enabled active skill names for the mock backend (including Vaal pair), and
 * the index of the gem that grants each one.
 */
function mockActiveSkills(
  gems: readonly GemView[],
): Pick<SkillGroupView, "active_skill_gems" | "active_skill_part_counts" | "active_skills"> {
  const entries = gems.flatMap((gem, index) => activeEntriesForGem(gem, index));
  return {
    active_skill_gems: entries.map((entry) => entry.gemIndex),
    active_skill_part_counts: entries.map((entry) => entry.partCount),
    active_skills: entries.map((entry) => entry.name),
  };
}

function demoGem(nameSpec: string, isSupport: boolean, quality: number): GemView {
  return {
    // Both demo gems are Strength gems.
    color: "str",
    corruption: null,
    count: 1,
    enabled: !isSupport,
    is_granted: false,
    is_support: isSupport,
    level: 20,
    name_spec: nameSpec,
    part_count: 0,
    quality,
    skill_mine_count: null,
    skill_part: null,
    skill_stage_count: null,
    vaal_skills: [],
  };
}

/** Spirit reservation fields of a demo group. Only an evaluated PoE 2 build reserves Spirit. */
function demoSpirit(
  game: Game,
  evaluated: boolean,
): Pick<
  SkillGroupView,
  "spirit_reservation_active" | "spirit_reserved_flat" | "spirit_reserved_percent"
> {
  if (game !== "poe2" || !evaluated) {
    return {
      spirit_reservation_active: null,
      spirit_reserved_flat: null,
      spirit_reserved_percent: null,
    };
  }
  return { spirit_reservation_active: true, spirit_reserved_flat: 30, spirit_reserved_percent: 0 };
}

/** Weapon sets of a demo group, which both sets can use. Only a PoE 2 group has them. */
function mockWeaponSets(game: Game, sets: SkillWeaponSets = "both"): GroupWeaponSets | null {
  if (game !== "poe2") {
    return null;
  }
  return { fixed: null, set1_valid: true, set2_valid: true, sets };
}

/** Spirit reservation and weapon set fields of a new group. */
function initialPoe2Fields(
  build: BuildView,
): Pick<
  SkillGroupView,
  "spirit_reservation_active" | "spirit_reserved_flat" | "spirit_reserved_percent" | "weapon_sets"
> {
  const weapon_sets = mockWeaponSets(build.game);
  if (build.game === "poe2" && build.evaluated) {
    return {
      spirit_reservation_active: true,
      spirit_reserved_flat: 0,
      spirit_reserved_percent: 0,
      weapon_sets,
    };
  }
  return {
    spirit_reservation_active: null,
    spirit_reserved_flat: null,
    spirit_reserved_percent: null,
    weapon_sets,
  };
}

/** The Cleave group of the demo build. */
function demoSkillGroups(game: Game, evaluated: boolean): readonly SkillGroupView[] {
  const gems = [demoGem("Cleave", false, 20), demoGem("Melee Physical Damage", true, 0)];
  return [
    {
      ...mockActiveSkills(gems),
      ...demoSpirit(game, evaluated),
      enabled: true,
      gems,
      granted_by: null,
      group_count: null,
      imbued_support: null,
      include_in_full_dps: false,
      is_persistent_buff: false,
      label: "Main",
      main_active_skill: 1,
      main_active_skill_calcs: 1,
      optimise_sockets: "hidden",
      slot: "Weapon 1",
      source: null,
      weapon_sets: mockWeaponSets(game),
    },
  ];
}

function updateGroup(
  build: BuildView,
  groupIndex: number,
  update: (group: SkillGroupView) => SkillGroupView,
): BuildView {
  if (build.skills[groupIndex] === undefined) {
    throw new Error(`skill group ${groupIndex} not found in the active build`);
  }
  const skills = build.skills.map((group, index) => {
    if (index === groupIndex) {
      return update(group);
    }
    return group;
  });
  return { ...build, skills };
}

function trimmedOrNull(value: string | null): string | null {
  const trimmed = value?.trim();
  if (trimmed === undefined || trimmed === "") {
    return null;
  }
  return trimmed;
}

function shouldClearImbued(
  groups: readonly SkillGroupView[],
  groupIndex: number,
  nextSlot: string | null,
): boolean {
  const group = groups[groupIndex];
  if (group === undefined || group.imbued_support === null || group.slot === nextSlot) {
    return false;
  }
  if (nextSlot === null) {
    return true;
  }
  return groups.some(
    (other, index) =>
      index !== groupIndex && other.slot === nextSlot && other.imbued_support !== null,
  );
}

function validateSkillGroupUpdate(input: UpdateSkillGroupInput): void {
  const { groupCount, label, mainActiveSkill, slot, weaponSets } = input;
  if (
    label === undefined &&
    slot === undefined &&
    groupCount === undefined &&
    mainActiveSkill === undefined &&
    weaponSets === undefined
  ) {
    throw new Error("skill group update requires at least one field");
  }
  if (
    groupCount !== undefined &&
    groupCount !== null &&
    (!Number.isInteger(groupCount) || groupCount < 0 || groupCount > 999)
  ) {
    throw new Error(`group count ${groupCount} is not in 0..=999`);
  }
  if (
    mainActiveSkill !== undefined &&
    (!Number.isInteger(mainActiveSkill) || mainActiveSkill < 1)
  ) {
    throw new Error("main active skill must be at least 1");
  }
}

function resolveOptionalField<TValue>(current: TValue, next: TValue | undefined): TValue {
  if (next === undefined) {
    return current;
  }
  return next;
}

function resolveNextSlot(group: SkillGroupView, slot: string | null | undefined): string | null {
  if (slot === undefined) {
    return group.slot;
  }
  const nextSlot = trimmedOrNull(slot);
  if (group.source !== null && nextSlot !== group.slot) {
    throw new Error("a skill group from an item cannot change its slot");
  }
  return nextSlot;
}

function resolveNextLabel(current: string | null, label: string | null | undefined): string | null {
  if (label === undefined) {
    return current;
  }
  return trimmedOrNull(label);
}

function applySkillGroupPatch(
  build: BuildView,
  group: SkillGroupView,
  input: UpdateSkillGroupInput,
): SkillGroupView {
  const nextSlot = resolveNextSlot(group, input.slot);
  let nextImbued = group.imbued_support;
  if (input.slot !== undefined && shouldClearImbued(build.skills, input.groupIndex, nextSlot)) {
    nextImbued = null;
  }
  return {
    ...group,
    group_count: resolveOptionalField(group.group_count, input.groupCount),
    imbued_support: nextImbued,
    label: resolveNextLabel(group.label, input.label),
    main_active_skill: input.mainActiveSkill ?? group.main_active_skill,
    slot: nextSlot,
    weapon_sets:
      group.weapon_sets && mockWeaponSets(build.game, input.weaponSets ?? group.weapon_sets.sets),
  };
}

/**
 * Mirrors desktop `update_skill_group`: updates label, slot, group count, main active skill, and
 * weapon sets.
 */
function updateSkillGroup(build: BuildView, input: UpdateSkillGroupInput): BuildView {
  validateSkillGroupUpdate(input);
  return updateGroup(build, input.groupIndex, (group) => applySkillGroupPatch(build, group, input));
}

/** Mirrors the desktop rules: PoE 1 only, a slot is needed, and a slot holds one imbued support. */
function setImbuedSupport(
  build: BuildView,
  groupIndex: number,
  imbuedSupport: string | null,
): BuildView {
  const name = trimmedOrNull(imbuedSupport);
  return updateGroup(build, groupIndex, (group) => {
    if (name !== null) {
      if (build.game !== "poe1") {
        throw new Error("only PoE 1 skill groups have an imbued support");
      }
      if (group.slot === null) {
        throw new Error("an imbued support needs a skill group that is socketed in a slot");
      }
      const slotTaken = build.skills.some(
        (other, index) =>
          index !== groupIndex && other.slot === group.slot && other.imbued_support !== null,
      );
      if (slotTaken) {
        throw new Error(`slot '${group.slot}' already has an imbued support`);
      }
    }
    return { ...group, imbued_support: name };
  });
}

export {
  demoSkillGroups,
  initialPoe2Fields,
  mockActiveSkills,
  mockWeaponSets,
  setImbuedSupport,
  updateGroup,
  updateSkillGroup,
};
