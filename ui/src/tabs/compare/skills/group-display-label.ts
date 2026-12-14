// Shared socket group display label formatting (`CalcSetup.lua:1990-2002`).

import type { SkillGroupView } from "../../../backend/types";

const EMPTY = 0;
const FIRST_GROUP = 1;
const FIRST_GEM = 0;

/**
 * The display label of a socket group: its user label, else its enabled active skills joined with
 * `", "`, else its first gem name, else `Group <n>`.
 */
function groupDisplayLabel(group: SkillGroupView, index: number): string {
  const label = group.label?.trim() ?? "";
  if (label !== "") {
    return label;
  }
  if (group.active_skills.length > EMPTY) {
    return group.active_skills.join(", ");
  }
  const firstGem = group.gems[FIRST_GEM]?.name_spec.trim() ?? "";
  if (firstGem !== "") {
    return firstGem;
  }
  return `Group ${index + FIRST_GROUP}`;
}

export { groupDisplayLabel };
