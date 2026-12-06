// The mock implements the async IpcClient interface without waiting.
/* oxlint-disable typescript/require-await */

// Mock DPS values and 1-based skill indexes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// BuildView objects and mock callbacks are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BuildView,
  CalcsInspectView,
  CalcsSkillTarget,
  FullDpsSkillRow,
  Game,
  GemView,
  IpcClient,
  SkillGroupView,
  StatMap,
} from "../types";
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

/** The skill group and gem commands of the mock backend. `edit` applies and records an edit. */
function createSkillMockCommands(
  edit: (fn: (build: BuildView) => BuildView) => BuildView,
): SkillMockCommands {
  return {
    addGem: async (input) => edit((build) => addGem(build, input)),
    addSkillGroup: async (label, slot) => edit((build) => addSkillGroup(build, label, slot)),
    removeGem: async (groupIndex, gemIndex) =>
      edit((build) => removeGem(build, groupIndex, gemIndex)),
    removeSkillGroup: async (groupIndex) => edit((build) => removeSkillGroup(build, groupIndex)),
    setGemSkillPart: async (groupIndex, gemIndex, skillPart) =>
      edit((build) => setGemSkillPart(build, [groupIndex, gemIndex], skillPart)),
    setImbuedSupport: async (groupIndex, imbuedSupport) =>
      edit((build) => setImbuedSupport(build, groupIndex, imbuedSupport)),
    setMainSocketGroup: async (mainSocketGroup) =>
      edit((build) => setMainSocketGroup(build, mainSocketGroup)),
    setSkillGroupFullDps: async (groupIndex, includeInFullDps) =>
      edit((build) => setSkillGroupFullDps(build, groupIndex, includeInFullDps)),
    toggleGem: async (groupIndex, gemIndex) =>
      edit((build) => toggleGem(build, groupIndex, gemIndex)),
    toggleSkillGroup: async (groupIndex) => edit((build) => toggleGroup(build, groupIndex)),
    updateGem: async (input) => edit((build) => updateGem(build, input)),
    updateSkillGroup: async (input) => edit((build) => updateSkillGroup(build, input)),
  };
}

const INSPECTED_OFFENCE_STATS: readonly string[] = [
  "AverageDamage",
  "AverageHit",
  "CombinedDPS",
  "TotalDPS",
];

interface ResolvedTarget {
  readonly groupIndex: number;
  readonly active: number | undefined;
  readonly part: number;
  readonly savedPart: number;
  readonly skillName: string | undefined;
}

function gemAt(group: SkillGroupView, index: number): GemView | undefined {
  const gemIndex = group.active_skill_gems[index];
  if (gemIndex === undefined) {
    return undefined;
  }
  return group.gems[gemIndex];
}

function requireInRange(value: number, max: number, what: string): void {
  if (!Number.isInteger(value) || value < 1 || value > max) {
    throw new Error(`${what} ${value} is not in 1..=${max}`);
  }
}

function resolveMainGroupIndex(build: BuildView): number {
  if (build.game === "poe1" && build.skills.length > 0) {
    return Math.min(Math.max(build.main_socket_group, 1), build.skills.length) - 1;
  }
  return build.main_socket_group - 1;
}

function clampedActiveSkill(group: SkillGroupView | undefined): number | undefined {
  if (group === undefined || group.active_skills.length === 0) {
    return undefined;
  }
  return Math.min(Math.max(group.main_active_skill, 1), group.active_skills.length);
}

function activeSkillName(
  group: SkillGroupView | undefined,
  active: number | undefined,
): string | undefined {
  if (group === undefined || active === undefined) {
    return undefined;
  }
  return group.active_skills[active - 1];
}

function resolvePart(
  group: SkillGroupView,
  active: number | undefined,
  target: CalcsSkillTarget,
): { readonly part: number; readonly savedPart: number } {
  const index = (active ?? 0) - 1;
  const gem = gemAt(group, index);
  const savedPart = gem?.skill_part ?? 1;
  if (target.skill_part === undefined) {
    return { part: savedPart, savedPart };
  }
  const partCount = group.active_skill_part_counts[index];
  if (active === undefined || gem === undefined || partCount === undefined) {
    throw new Error("the skill group has no active skill");
  }
  requireInRange(target.skill_part, Math.max(partCount, 1), "skill part");
  return { part: target.skill_part, savedPart };
}

/** Mirrors the desktop validation of a non-default Calcs skill target. */
function resolveTarget(build: BuildView, target: CalcsSkillTarget): ResolvedTarget {
  const groupIndex = target.group_index ?? resolveMainGroupIndex(build);
  const group = build.skills[groupIndex];
  if (!Number.isInteger(groupIndex) || group === undefined) {
    throw new Error(`skill group ${groupIndex} is not in 0..${build.skills.length}`);
  }
  let active = clampedActiveSkill(group);
  if (target.active_skill !== undefined) {
    requireInRange(target.active_skill, group.active_skills.length, "active skill");
    active = target.active_skill;
  }
  const { part, savedPart } = resolvePart(group, active, target);
  return { active, groupIndex, part, savedPart, skillName: activeSkillName(group, active) };
}

function targetScale(build: BuildView, resolved: ResolvedTarget): number {
  const mainGroupIndex = resolveMainGroupIndex(build);
  const { active, groupIndex, part, savedPart } = resolved;
  if (
    groupIndex === mainGroupIndex &&
    active === clampedActiveSkill(build.skills[mainGroupIndex]) &&
    part === savedPart
  ) {
    return 1;
  }
  return 0.5 + groupIndex * 0.1 + ((active ?? 1) - 1) * 0.1 + (part - 1) * 0.05;
}

function scaledStats(stats: StatMap, scale: number): StatMap {
  const scaled: Record<string, number | null> = { ...stats };
  for (const key of INSPECTED_OFFENCE_STATS) {
    const value = stats[key];
    if (typeof value === "number") {
      scaled[key] = value * scale;
    }
  }
  return scaled;
}

/** Full DPS total from the included skill rows (`0` when no groups count toward Full DPS). */
function fullDpsTotal(rows: readonly FullDpsSkillRow[]): number {
  return rows.reduce((sum, row) => sum + row.combined_dps, 0);
}

/** Display name of the build's resolved main active skill, if any. */
function mainSkillName(build: BuildView): string | undefined {
  const group = build.skills[resolveMainGroupIndex(build)];
  return group?.active_skills[(clampedActiveSkill(group) ?? 0) - 1];
}

/** Full DPS rows of the enabled skill groups that count toward Full DPS. */
function mockFullDpsSkills(
  build: BuildView,
  mainDps: number,
  mainOverride?: Pick<ResolvedTarget, "active" | "groupIndex">,
): readonly FullDpsSkillRow[] {
  const mainGroupIndex = mainOverride?.groupIndex ?? resolveMainGroupIndex(build);
  const included = build.skills.flatMap((group, groupIndex) => {
    if (!group.enabled || !group.include_in_full_dps) {
      return [];
    }
    const isMain = groupIndex === mainGroupIndex;
    const hit = group.gems.filter((gem) => gem.enabled).length * 25_000 + Number(isMain) * mainDps;
    return [{ group, groupIndex, hit, isMain }];
  });
  const total = included.reduce((sum, { hit }) => sum + hit, 0);
  return included.map(({ group, groupIndex, hit, isMain }) => {
    let picked = clampedActiveSkill(group);
    if (isMain && mainOverride !== undefined) {
      ({ active: picked } = mainOverride);
    }
    const skillName = activeSkillName(group, picked) ?? "Skill";
    return {
      combined_dps: hit,
      count: 1,
      dot_dps: 0,
      group_index: groupIndex,
      group_label: group.label ?? skillName,
      hit_dps: hit,
      share_percent: (hit / Math.max(total, 1)) * 100,
      skill_name: skillName,
    };
  });
}

function inspectViewOf(build: BuildView): CalcsInspectView {
  return {
    flags: build.flags,
    full_dps_skills: build.full_dps_skills,
    non_finite_stats: build.non_finite_stats,
    stats: build.stats,
    strings: build.strings,
    warnings: build.warnings,
  };
}

function inspectResolved(build: BuildView, resolved: ResolvedTarget): CalcsInspectView {
  const stats = scaledStats(build.stats, targetScale(build, resolved));
  const mainDps = stats["TotalDPS"] ?? 0;
  const fullDpsSkills = mockFullDpsSkills(build, mainDps, resolved);
  const strings = { ...build.strings };
  if (resolved.skillName !== undefined) {
    strings["MainSkillName"] = resolved.skillName;
  }
  return {
    ...inspectViewOf(build),
    full_dps_skills: fullDpsSkills,
    stats: { ...stats, FullDPS: fullDpsTotal(fullDpsSkills) },
    strings,
  };
}

/** Mock calculation of the build with the main skill of `target`. The build stays unchanged. */
function mockInspectCalcs(
  build: BuildView | undefined,
  loaded: ReadonlySet<Game>,
  target: CalcsSkillTarget,
): CalcsInspectView {
  if (build === undefined) {
    throw new Error("no active build");
  }
  if (!loaded.has(build.game)) {
    throw new Error(`game data for ${build.game} is not loaded`);
  }
  if (Object.values(target).every((value) => value === undefined)) {
    return inspectViewOf(build);
  }
  return inspectResolved(build, resolveTarget(build, target));
}

/** The build with the stats of `target`, for breakdowns of another skill. */
function buildForTarget(
  build: BuildView | undefined,
  loaded: ReadonlySet<Game>,
  target: CalcsSkillTarget | undefined,
): BuildView | undefined {
  if (build === undefined || target === undefined || !loaded.has(build.game)) {
    return build;
  }
  return { ...build, ...mockInspectCalcs(build, loaded, target) };
}

export {
  buildForTarget,
  createSkillMockCommands,
  fullDpsTotal,
  mainSkillName,
  mockFullDpsSkills,
  mockInspectCalcs,
};
