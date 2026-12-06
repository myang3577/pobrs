import type { SkillGroupView } from "../../../backend/types";

interface ActiveSkillOption {
  readonly index: number;
  readonly label: string;
}

const FIRST_ACTIVE_INDEX = 1;

/**
 * Returns the 1-based active skill choices for a skill group from the backend-resolved
 * `group.active_skills` list (which matches the calculation's `main_active_skill` indexes).
 */
function activeSkillOptions(group: SkillGroupView): readonly ActiveSkillOption[] {
  const options: ActiveSkillOption[] = group.active_skills.map((label, offset) => ({
    index: offset + FIRST_ACTIVE_INDEX,
    label,
  }));
  if (group.main_active_skill > options.length && group.main_active_skill > FIRST_ACTIVE_INDEX) {
    options.push({
      index: group.main_active_skill,
      label: `Active skill ${group.main_active_skill}`,
    });
  }
  return options;
}

export { activeSkillOptions };
