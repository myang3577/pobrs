// SkillGroupView uses null for Option::None.

import type {
  BuildView,
  CalcsSkillTarget,
  Game,
  GemView,
  SkillGroupView,
} from "../../../backend/types";
import type { CalcsOptionValues } from "../sections/calcs-options";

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

/** String key of a skill target. */
function calcsTargetKey(target: CalcsSkillTarget = {}): string {
  return `${target.group_index ?? "main"}:${target.mode ?? ""}:${target.show_minion ?? false}`;
}

function sameStrings(left: readonly string[], right: readonly string[]): boolean {
  return left.length === right.length && left.every((value, index) => value === right[index]);
}

function normalizeSkillName(name: string): string {
  if (name.startsWith("Companion:")) {
    return "Companion:";
  }
  if (name.startsWith("Spectre:")) {
    return "Spectre:";
  }
  return name;
}

function gemSignature(gem: GemView): string {
  return `${normalizeSkillName(gem.name_spec)}\0${gem.level ?? ""}\0${gem.quality ?? ""}\0${gem.enabled}`;
}

function fingerprintOf(build: BuildView, group: SkillGroupView): GroupFingerprint {
  return {
    activeSkillSet: build.active_skill_set,
    activeSkills: group.active_skills.map(normalizeSkillName),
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
    sameStrings(group.active_skills.map(normalizeSkillName), fingerprint.activeSkills) &&
    sameStrings(group.gems.map(gemSignature), fingerprint.gemSignatures)
  );
}

function targetGroup(
  build: BuildView,
  { group_index: groupIndex }: CalcsSkillTarget,
): SkillGroupView | undefined {
  if (groupIndex === undefined) {
    return undefined;
  }
  return build.skills[groupIndex];
}

function isSelectionValid(
  selection: StoredSelection | undefined,
  build: BuildView | undefined,
  resetCount: number,
): boolean {
  if (selection === undefined || build === undefined || selection.resetCount !== resetCount) {
    return false;
  }
  const group = targetGroup(build, selection.target);
  return group !== undefined && matchesGroupIdentity(build, group, selection.fingerprint);
}

function createSelection(
  build: BuildView | undefined,
  target: CalcsSkillTarget | undefined,
  resetCount: number,
): StoredSelection | undefined {
  if (build === undefined || target === undefined) {
    return undefined;
  }
  const group = targetGroup(build, target);
  if (group === undefined) {
    return undefined;
  }
  return { fingerprint: fingerprintOf(build, group), resetCount, target };
}

/** The target of the backend query. The main skill and the default options have no fields. */
function queryTarget(
  target: CalcsSkillTarget | undefined,
  options: CalcsOptionValues,
): CalcsSkillTarget {
  return {
    ...target,
    ...(options.mode !== "effective" && { mode: options.mode }),
    ...(options.showMinion && { show_minion: true }),
  };
}

export { calcsTargetKey, createSelection, isSelectionValid, queryTarget };
export type { StoredSelection };
