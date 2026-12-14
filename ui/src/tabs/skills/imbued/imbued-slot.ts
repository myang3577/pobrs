import type { SkillGroupView } from "../../../backend/types";

/**
 * Whether another group in the same slot holds the imbued support, so this group (with none) cannot
 * set one. Upstream `SkillsTab.lua` `isImbuedEnabled`.
 */
function hasImbuedElsewhere(groups: readonly SkillGroupView[], groupIndex: number): boolean {
  const group = groups[groupIndex];
  if (group === undefined || group.slot === null || group.imbued_support !== null) {
    return false;
  }
  return groups.some(
    (other, index) =>
      index !== groupIndex && other.slot === group.slot && other.imbued_support !== null,
  );
}

export { hasImbuedElsewhere };
