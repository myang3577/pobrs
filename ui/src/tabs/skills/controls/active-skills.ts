import type { GemOption, GemView, SkillGroupView } from "../../../backend/types";

interface ActiveSkillOption {
  readonly index: number;
  readonly label: string;
}

function isSupportGem(gem: GemView, catalog: readonly GemOption[]): boolean {
  const exactActive = catalog.some((entry) => !entry.is_support && entry.name === gem.name_spec);
  if (exactActive) {
    return false;
  }
  const supportMatch = catalog.some(
    (entry) =>
      entry.is_support &&
      (entry.name === gem.name_spec || entry.name === `${gem.name_spec} Support`),
  );
  if (supportMatch) {
    return true;
  }
  return gem.name_spec.endsWith(" Support");
}

const FIRST_ACTIVE_INDEX = 1;

/**
 * Returns the 1-based active skill choices for a skill group. Uses the gem catalog when loaded and
 * falls back to treating non-`" Support"` enabled gems as active when unloaded.
 */
function activeSkillOptions(
  group: SkillGroupView,
  catalog: readonly GemOption[],
): readonly ActiveSkillOption[] {
  const options: ActiveSkillOption[] = [];
  for (const gem of group.gems) {
    if (gem.enabled && !isSupportGem(gem, catalog)) {
      options.push({ index: options.length + FIRST_ACTIVE_INDEX, label: gem.name_spec });
    }
  }
  if (group.main_active_skill > options.length && group.main_active_skill > FIRST_ACTIVE_INDEX) {
    options.push({
      index: group.main_active_skill,
      label: `Active skill ${group.main_active_skill}`,
    });
  }
  return options;
}

export { activeSkillOptions };
