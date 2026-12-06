// Skill group and gem diff of two mock builds, mirroring Rust `pob-core/src/compare/items_skills`.
/* oxlint-disable unicorn/no-null */

// Zero, one, and 1-based positions read clearer as literals; short ternaries keep helpers flat.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, GemDiff, GemView, SkillGroupDiff } from "../../types";
import { kindOf } from "./compare-items";

type Group = BuildView["skills"][number];

function sameGem(left: GemView, right: GemView): boolean {
  return (
    left.name_spec === right.name_spec &&
    left.level === right.level &&
    left.quality === right.quality &&
    left.enabled === right.enabled &&
    left.count === right.count &&
    left.skill_part === right.skill_part &&
    left.skill_mine_count === right.skill_mine_count &&
    left.skill_stage_count === right.skill_stage_count
  );
}

function gemDiffEntry(from: GemView | undefined, to: GemView | undefined): GemDiff | undefined {
  const kind = kindOf(from !== undefined, to !== undefined);
  const gem = to ?? from;
  if (kind === undefined || gem === undefined) {
    return undefined;
  }
  return {
    base_enabled: from?.enabled ?? null,
    base_level: from?.level ?? null,
    base_quality: from?.quality ?? null,
    kind,
    name: gem.name_spec,
    target_enabled: to?.enabled ?? null,
    target_level: to?.level ?? null,
    target_quality: to?.quality ?? null,
  };
}

function findExactMatches(
  baseGems: readonly GemView[],
  targetGems: readonly GemView[],
): { readonly matchedBase: ReadonlySet<number>; readonly usedTarget: Set<number> } {
  const matchedBase = new Set<number>();
  const usedTarget = new Set<number>();
  for (const [baseIndex, gem] of baseGems.entries()) {
    const matchIndex = targetGems.findIndex(
      (other, targetIndex) => !usedTarget.has(targetIndex) && sameGem(gem, other),
    );
    if (matchIndex !== -1) {
      matchedBase.add(baseIndex);
      usedTarget.add(matchIndex);
    }
  }
  return { matchedBase, usedTarget };
}

function pairBaseGem(
  gem: GemView,
  targetGems: readonly GemView[],
  usedTarget: Set<number>,
): GemDiff | undefined {
  const matchIndex = targetGems.findIndex(
    (other, targetIndex) =>
      !usedTarget.has(targetIndex) && gem.name_spec !== "" && other.name_spec === gem.name_spec,
  );
  if (matchIndex !== -1) {
    usedTarget.add(matchIndex);
  }
  return gemDiffEntry(gem, matchIndex === -1 ? undefined : targetGems[matchIndex]);
}

/** Matches exact gems first, then remaining gems by name one-to-one, preserving duplicates. */
function diffGems(from: Group | undefined, to: Group | undefined): readonly GemDiff[] {
  const baseGems = from?.gems ?? [];
  const targetGems = to?.gems ?? [];
  const { matchedBase, usedTarget } = findExactMatches(baseGems, targetGems);
  const baseDiffs = baseGems.flatMap((gem, index) => {
    if (matchedBase.has(index)) {
      return [];
    }
    const entry = pairBaseGem(gem, targetGems, usedTarget);
    return entry === undefined ? [] : [entry];
  });
  const addedDiffs = targetGems.flatMap((gem, index) => {
    if (usedTarget.has(index)) {
      return [];
    }
    const entry = gemDiffEntry(undefined, gem);
    return entry === undefined ? [] : [entry];
  });
  return [...baseDiffs, ...addedDiffs];
}

function sameGroupSettings(from: Group, to: Group): boolean {
  return (
    from.slot === to.slot &&
    from.enabled === to.enabled &&
    from.source === to.source &&
    from.imbued_support === to.imbued_support &&
    from.main_active_skill === to.main_active_skill &&
    from.include_in_full_dps === to.include_in_full_dps &&
    from.group_count === to.group_count
  );
}

function groupLabel(group: Group, index: number): string {
  const trimmed = group.label?.trim() ?? "";
  if (trimmed !== "") {
    return trimmed;
  }
  return group.gems[0]?.name_spec ?? `Group ${index}`;
}

function diffGroup(
  index: number,
  from: Group | undefined,
  to: Group | undefined,
): SkillGroupDiff[] {
  const kind = kindOf(from !== undefined, to !== undefined);
  const gemDiffs = diffGems(from, to);
  const settingsChanged = from !== undefined && to !== undefined && !sameGroupSettings(from, to);
  const group = to ?? from;
  if (
    kind === undefined ||
    group === undefined ||
    (kind === "changed" && !settingsChanged && gemDiffs.length === 0)
  ) {
    return [];
  }
  const position = index + 1;
  return [
    {
      base_enabled: from?.enabled ?? null,
      base_full_dps: from?.include_in_full_dps ?? null,
      gem_diffs: gemDiffs,
      index: position,
      kind,
      label: groupLabel(group, position),
      target_enabled: to?.enabled ?? null,
      target_full_dps: to?.include_in_full_dps ?? null,
    },
  ];
}

/** Compares the groups of the active skill sets by position. */
function diffSkills(base: BuildView, target: BuildView): readonly SkillGroupDiff[] {
  const count = Math.max(base.skills.length, target.skills.length);
  return Array.from({ length: count }, (_entry, index) =>
    diffGroup(index, base.skills[index], target.skills[index]),
  ).flat();
}

export { diffSkills };
