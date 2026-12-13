import type { BuildView, SkillGroupView } from "../../backend/types";

const FIRST_POSITION = 1;

/** The main skill group and its index. The calculation uses the last group for a high index. */
function mainGroup(
  build: Pick<BuildView, "main_socket_group" | "skills">,
): { readonly group: SkillGroupView; readonly groupIndex: number } | undefined {
  const groupIndex = Math.min(build.main_socket_group, build.skills.length) - FIRST_POSITION;
  const group = build.skills[groupIndex];
  if (group === undefined) {
    return undefined;
  }
  return { group, groupIndex };
}

/** The 1-based choice among the group's active skills. Zero when the group has no active skill. */
function mainActiveSkill(
  group: Pick<SkillGroupView, "main_active_skill" | "active_skills">,
): number {
  return Math.min(Math.max(group.main_active_skill, FIRST_POSITION), group.active_skills.length);
}

export { mainActiveSkill, mainGroup };
