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

/** The 1-based active skill and skill part that a target selects. */
interface ResolvedTarget {
  readonly groupIndex: number;
  readonly active: number;
  readonly part: number;
}

function requireInRange(value: number, max: number, what: string): void {
  if (!Number.isInteger(value) || value < 1 || value > max) {
    throw new Error(`${what} ${value} is not in 1..=${max}`);
  }
}

function targetPart(group: SkillGroupView, active: number, target: CalcsSkillTarget): number {
  const gem = group.gems[group.active_skill_gems[active - 1] ?? -1];
  const part = target.skill_part ?? 1;
  requireInRange(part, Math.max(gem?.part_count ?? 1, 1), "skill part");
  return part;
}

/** Mirrors the desktop validation of a Calcs skill target. */
function resolveTarget(build: BuildView, target: CalcsSkillTarget): ResolvedTarget {
  const groupIndex = target.group_index ?? build.main_socket_group - 1;
  const group = build.skills[groupIndex];
  if (group === undefined) {
    throw new Error(`skill group ${groupIndex} is not in 0..${build.skills.length}`);
  }
  const active = target.active_skill ?? group.main_active_skill;
  if (target.active_skill !== undefined) {
    requireInRange(active, group.active_skills.length, "active skill");
  }
  return { active, groupIndex, part: targetPart(group, active, target) };
}

/** Offence scale of the mock calculation of a skill other than the main skill. */
function targetScale(build: BuildView, target: CalcsSkillTarget): number {
  const { active, groupIndex, part } = resolveTarget(build, target);
  const mainActive = build.skills[groupIndex]?.main_active_skill;
  const main = groupIndex === build.main_socket_group - 1 && active === mainActive && part === 1;
  if (main) {
    return 1;
  }
  return 0.5 + groupIndex * 0.1 + (active - 1) * 0.1 + (part - 1) * 0.05;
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
  return {
    flags: build.flags,
    full_dps_skills: build.full_dps_skills,
    non_finite_stats: build.non_finite_stats,
    stats: scaledStats(build.stats, targetScale(build, target)),
    strings: build.strings,
    warnings: build.warnings,
  };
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
  return { ...build, stats: mockInspectCalcs(build, loaded, target).stats };
}

function sharePercent(dps: number, total: number): number {
  if (total <= 0) {
    return 0;
  }
  return (dps / total) * 100;
}

/** Full DPS rows of the enabled skill groups that count toward Full DPS. */
function mockFullDpsSkills(build: BuildView, mainDps: number): readonly FullDpsSkillRow[] {
  const included = build.skills.flatMap((group, groupIndex) => {
    if (!group.enabled || !group.include_in_full_dps) {
      return [];
    }
    const isMain = groupIndex === build.main_socket_group - 1;
    const hit = group.gems.filter((gem) => gem.enabled).length * 25_000 + Number(isMain) * mainDps;
    return [{ group, groupIndex, hit }];
  });
  const total = included.reduce((sum, { hit }) => sum + hit, 0);
  return included.map(({ group, groupIndex, hit }) => {
    const skillName = group.active_skills[group.main_active_skill - 1] ?? "Skill";
    return {
      combined_dps: hit,
      count: 1,
      dot_dps: 0,
      group_index: groupIndex,
      group_label: group.label ?? skillName,
      hit_dps: hit,
      share_percent: sharePercent(hit, total),
      skill_name: skillName,
    };
  });
}

export { buildForTarget, createSkillMockCommands, mockFullDpsSkills, mockInspectCalcs };
