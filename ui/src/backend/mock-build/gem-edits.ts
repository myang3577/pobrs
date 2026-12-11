// Demo edits mirror Rust validation bounds and Option<u32> null values.
/* oxlint-disable eslint/no-magic-numbers */

import type { BuildView, GemView, UpdateGemInput } from "../types";
import { updateGroup } from "./skill-groups";

function updateGemAt(
  build: BuildView,
  [groupIndex, gemIndex]: readonly [number, number],
  update: (gem: GemView) => GemView,
): BuildView {
  return updateGroup(build, groupIndex, (group) => {
    if (group.gems[gemIndex] === undefined) {
      throw new Error(`gem ${gemIndex} not found in the skill group`);
    }
    const gems = group.gems.map((gem, index) => {
      if (index === gemIndex) {
        return update(gem);
      }
      return gem;
    });
    return { ...group, gems };
  });
}

function assertCountRange(label: string, value: number | null | undefined): void {
  if (value === undefined || value === null) {
    return;
  }
  if (!Number.isInteger(value) || value < 0 || value > 999) {
    throw new Error(`${label} ${value} is not in 0..=999`);
  }
}

function hasGemPatchField(input: UpdateGemInput): boolean {
  return (
    input.level !== undefined ||
    input.quality !== undefined ||
    input.count !== undefined ||
    input.skillMineCount !== undefined ||
    input.skillStageCount !== undefined ||
    input.enableGlobal1 !== undefined ||
    input.enableGlobal2 !== undefined ||
    input.corruption !== undefined
  );
}

function validateGemUpdate(input: UpdateGemInput): void {
  const { count, level, quality, skillMineCount, skillStageCount } = input;
  if (!hasGemPatchField(input)) {
    throw new Error("gem update requires at least one field");
  }
  if (level !== undefined && (!Number.isInteger(level) || level < 1 || level > 40)) {
    throw new Error(`gem level ${level} is not in 1..=40`);
  }
  if (quality !== undefined && (!Number.isInteger(quality) || quality < 0 || quality > 100)) {
    throw new Error(`gem quality ${quality} is not in 0..=100`);
  }
  assertCountRange("gem count", count);
  assertCountRange("skill mine count", skillMineCount);
  assertCountRange("skill stage count", skillStageCount);
}

function resolveOptionalCount(
  current: number | null,
  next: number | null | undefined,
): number | null {
  if (next === undefined) {
    return current;
  }
  return next;
}

/** Mirrors desktop `update_gem`: updates level, quality, count, mine count, and stage count. */
function updateGem(build: BuildView, input: UpdateGemInput): BuildView {
  validateGemUpdate(input);
  const { count, gemIndex, groupIndex, level, quality, skillMineCount, skillStageCount } = input;
  const enabled = [input.enableGlobal1, input.enableGlobal2];
  return updateGemAt(build, [groupIndex, gemIndex], (gem) => ({
    ...gem,
    corruption: input.corruption ?? gem.corruption,
    count: count ?? gem.count,
    level: level ?? gem.level,
    quality: quality ?? gem.quality,
    skill_mine_count: resolveOptionalCount(gem.skill_mine_count, skillMineCount),
    skill_stage_count: resolveOptionalCount(gem.skill_stage_count, skillStageCount),
    vaal_skills: gem.vaal_skills.map((skill, index) => ({
      ...skill,
      enabled: enabled[index] ?? skill.enabled,
    })),
  }));
}

export { updateGem, updateGemAt };
