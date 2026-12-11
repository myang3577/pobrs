// SkillGroupView uses null for Option::None.

import type {
  BuildView,
  CalcsSkillTarget,
  Game,
  GemView,
  SkillGroupView,
} from "../../../backend/types";

interface GroupFingerprint {
  readonly activeSkillSet: number;
  readonly activeSkills: readonly string[];
  readonly game: Game;
  readonly gemSignatures: readonly string[];
  readonly groupCount: number;
  readonly label: string | null;
  readonly slot: string | null;
  readonly source: string | null;
}

interface StoredSelection {
  readonly target: CalcsSkillTarget;
  readonly fingerprint: GroupFingerprint;
  readonly resetCount: number;
}

const FIRST = 1;
const ZERO = 0;

/** Canonical string key for a skill target, independent of object property order. */
function calcsTargetKey(target: CalcsSkillTarget = {}): string {
  const { active_skill: skill, group_index: group, mode, skill_part: part } = target;
  return `${group ?? ""}:${skill ?? ""}:${part ?? ""}:${mode ?? ""}:${target.show_minion ?? false}`;
}

function sameStrings(left: readonly string[], right: readonly string[]): boolean {
  return left.length === right.length && left.every((value, index) => value === right[index]);
}

function gemSignature(gem: GemView): string {
  return `${gem.name_spec}\0${gem.level ?? ""}\0${gem.quality ?? ""}\0${gem.enabled}`;
}

function fingerprintOf(build: BuildView, group: SkillGroupView): GroupFingerprint {
  return {
    activeSkillSet: build.active_skill_set,
    activeSkills: group.active_skills,
    game: build.game,
    gemSignatures: group.gems.map(gemSignature),
    groupCount: build.skills.length,
    label: group.label,
    slot: group.slot,
    source: group.source,
  };
}

function matchesGroupIdentity(
  build: BuildView,
  group: SkillGroupView,
  fingerprint: GroupFingerprint,
): boolean {
  return (
    build.game === fingerprint.game &&
    build.active_skill_set === fingerprint.activeSkillSet &&
    build.skills.length === fingerprint.groupCount &&
    group.label === fingerprint.label &&
    group.slot === fingerprint.slot &&
    group.source === fingerprint.source &&
    sameStrings(group.active_skills, fingerprint.activeSkills) &&
    sameStrings(group.gems.map(gemSignature), fingerprint.gemSignatures)
  );
}

function gemForActiveIndex(group: SkillGroupView, index: number): GemView | undefined {
  const gemIndex = group.active_skill_gems[index];
  if (gemIndex === undefined) {
    return undefined;
  }
  return group.gems[gemIndex];
}

function activeSkillMaxPart(group: SkillGroupView, target: CalcsSkillTarget): number | undefined {
  const count = group.active_skills.length;
  if (count === ZERO) {
    return undefined;
  }
  const index =
    (target.active_skill ?? Math.min(Math.max(group.main_active_skill, FIRST), count)) - FIRST;
  const gem = gemForActiveIndex(group, index);
  const partCount = group.active_skill_part_counts[index];
  if (gem === undefined || partCount === undefined) {
    return undefined;
  }
  return Math.max(partCount, FIRST);
}

function isTargetInBounds(group: SkillGroupView, target: CalcsSkillTarget): boolean {
  const active = target.active_skill;
  if (active !== undefined && (active < FIRST || active > group.active_skills.length)) {
    return false;
  }
  if (target.skill_part === undefined) {
    return true;
  }
  const maxPart = activeSkillMaxPart(group, target);
  return maxPart !== undefined && target.skill_part >= FIRST && target.skill_part <= maxPart;
}

function isSelectionValid(
  selection: StoredSelection | undefined,
  build: BuildView | undefined,
  resetCount: number,
): boolean {
  if (selection === undefined || build === undefined || selection.resetCount !== resetCount) {
    return false;
  }
  const groupIndex = selection.target.group_index;
  if (groupIndex === undefined) {
    return false;
  }
  const group = build.skills[groupIndex];
  if (group === undefined || !matchesGroupIdentity(build, group, selection.fingerprint)) {
    return false;
  }
  return isTargetInBounds(group, selection.target);
}

function createSelection(
  build: BuildView | undefined,
  target: CalcsSkillTarget | undefined,
  resetCount: number,
): StoredSelection | undefined {
  if (build === undefined || target?.group_index === undefined) {
    return undefined;
  }
  const group = build.skills[target.group_index];
  if (group === undefined) {
    return undefined;
  }
  return { fingerprint: fingerprintOf(build, group), resetCount, target };
}

export { calcsTargetKey, createSelection, isSelectionValid };
export type { StoredSelection };
