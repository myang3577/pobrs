// Null values mirror Rust Option<T> IPC parameters; count limits read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { BuildView, GemView, SkillGroupView, UpdateSkillGroupInput } from "../types";

const VAAL_PREFIX = "Vaal ";

/** Computes ordered enabled active skill names for the mock backend (including Vaal pair). */
function mockActiveSkills(gems: readonly GemView[]): readonly string[] {
  const names: string[] = [];
  for (const gem of gems) {
    if (gem.enabled && !gem.is_support) {
      if (gem.name_spec.startsWith(VAAL_PREFIX)) {
        names.push(gem.name_spec, gem.name_spec.slice(VAAL_PREFIX.length));
      } else {
        names.push(gem.name_spec);
      }
    }
  }
  return names;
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
  const { groupCount, label, mainActiveSkill, slot } = input;
  if (
    label === undefined &&
    slot === undefined &&
    groupCount === undefined &&
    mainActiveSkill === undefined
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
  };
}

/**
 * Mirrors desktop `update_skill_group`: updates label, slot, group count, and main active skill.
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

export { mockActiveSkills, setImbuedSupport, updateGroup, updateSkillGroup };
