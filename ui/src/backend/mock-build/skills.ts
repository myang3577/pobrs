// Mock DPS values and 1-based skill indexes read clearer as literals, and null mirrors Rust.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// BuildView objects and mock callbacks are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BuildView,
  CalcsInspectView,
  CalcsSkillTarget,
  CellBreakdown,
  FullDpsSkillRow,
  Game,
  SkillGroupView,
  StatMap,
} from "../types";
import { mockCalcSections, mockCellBreakdown } from "./stats";
import type { CalcsSkillChoicesInput } from "../types/calcs";

const INSPECTED_OFFENCE_STATS: readonly string[] = [
  "AverageDamage",
  "AverageHit",
  "CombinedDPS",
  "TotalDPS",
];

interface ResolvedTarget {
  readonly groupIndex: number;
  readonly active: number | undefined;
  readonly skillName: string | undefined;
}

function resolveMainGroupIndex(build: BuildView): number {
  return Math.min(Math.max(build.main_socket_group, 1), build.skills.length) - 1;
}

function clampedSkill(group: SkillGroupView, selected: number): number | undefined {
  if (group.active_skills.length === 0) {
    return undefined;
  }
  return Math.min(Math.max(selected, 1), group.active_skills.length);
}

function clampedActiveSkill(group: SkillGroupView | undefined): number | undefined {
  return group && clampedSkill(group, group.main_active_skill);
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

function groupAt(build: BuildView, groupIndex: number): SkillGroupView {
  const group = build.skills[groupIndex];
  if (group === undefined) {
    throw new Error(`skill group ${groupIndex} is not in 0..${build.skills.length}`);
  }
  return group;
}

/** Mirrors the desktop validation of a Calcs skill target. */
function resolveTarget(build: BuildView, groupIndex: number): ResolvedTarget {
  const group = groupAt(build, groupIndex);
  const active = clampedSkill(group, group.main_active_skill_calcs);
  return { active, groupIndex, skillName: activeSkillName(group, active) };
}

function targetScale(build: BuildView, resolved: ResolvedTarget): number {
  const mainGroupIndex = resolveMainGroupIndex(build);
  const { active, groupIndex } = resolved;
  if (
    groupIndex === mainGroupIndex &&
    active === clampedActiveSkill(build.skills[mainGroupIndex])
  ) {
    return 1;
  }
  return 0.5 + groupIndex * 0.1 + ((active ?? 1) - 1) * 0.1;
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
    cell_breakdown: undefined,
    flags: build.flags,
    full_dps_skills: build.full_dps_skills,
    has_minion: false,
    non_finite_stats: build.non_finite_stats,
    sections: mockCalcSections(build, build.stats),
    skill_choices: build.skill_choices,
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
    cell_breakdown: undefined,
    flags: build.flags,
    full_dps_skills: fullDpsSkills,
    has_minion: false,
    non_finite_stats: build.non_finite_stats,
    sections: mockCalcSections(build, stats),
    // The mock has only the choices of the main output.
    skill_choices: null,
    stats: { ...stats, FullDPS: fullDpsTotal(fullDpsSkills) },
    strings,
    warnings: build.warnings,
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
  if (target.group_index === undefined) {
    return inspectViewOf(build);
  }
  return inspectResolved(build, resolveTarget(build, target.group_index));
}

/** Mirrors `update_calcs_skill_choices` for the active skill. */
function updateCalcsSkillChoices(build: BuildView, input: CalcsSkillChoicesInput): BuildView {
  const { groupIndex, activeSkill } = input;
  const group = groupAt(build, groupIndex);
  if (activeSkill === undefined) {
    return build;
  }
  if (clampedSkill(group, activeSkill) !== activeSkill) {
    throw new Error(`active skill ${activeSkill} is not in 1..=${group.active_skills.length}`);
  }
  const updated = { ...group, main_active_skill_calcs: activeSkill };
  return { ...build, skills: build.skills.with(groupIndex, updated) };
}

/** Adds the breakdown of `cell` to a mock calculation of `build`. */
function withCellBreakdown(
  build: BuildView | undefined,
  view: CalcsInspectView,
  cell: string | undefined,
): CalcsInspectView {
  if (build === undefined || cell === undefined) {
    return view;
  }
  return { ...view, cell_breakdown: mockCellBreakdown({ ...build, ...view }, cell) };
}

/** The breakdown of the Calcs cell of the sidebar stat with the breakdown `key`. */
function mockSidebarBreakdown(
  build: BuildView | undefined,
  loaded: ReadonlySet<Game>,
  key: string,
): CellBreakdown | undefined {
  if (build === undefined || !loaded.has(build.game)) {
    return undefined;
  }
  return mockCellBreakdown(build, key);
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
  fullDpsTotal,
  mainSkillName,
  mockFullDpsSkills,
  mockInspectCalcs,
  mockSidebarBreakdown,
  updateCalcsSkillChoices,
  withCellBreakdown,
};
export { mockCalcSections } from "./stats";
