// Inline handlers are idiomatic React; DOM events are mutable browser objects.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { EnchantmentSkillGroup } from "../../../../../backend/types";
import type { JSX } from "react";

interface EnchantSkillRowProps {
  readonly activeSkill: EnchantmentSkillGroup | undefined;
  readonly effectiveAllSkills: boolean;
  readonly hasUsedSkills: boolean;
  readonly skills: readonly EnchantmentSkillGroup[];
  readonly onSelectSkill: (skill: string) => void;
  readonly onToggleAll: (checked: boolean) => void;
}

/** Skill and All skills controls of the PoE 1 Enchant Item dialog for Helmets. */
function EnchantSkillRow({
  activeSkill,
  effectiveAllSkills,
  hasUsedSkills,
  skills,
  onSelectSkill,
  onToggleAll,
}: EnchantSkillRowProps): JSX.Element {
  return (
    <div className="craft-row">
      <label className="item-control-row">
        <span>Skill:</span>
        <select
          value={activeSkill?.skill ?? ""}
          onChange={(event) => {
            onSelectSkill(event.target.value);
          }}
        >
          {skills.map((entry) => (
            <option key={entry.skill} value={entry.skill}>
              {entry.skill}
            </option>
          ))}
        </select>
      </label>
      <label className="craft-checkbox" title="Show all skills, not just those used by this build.">
        <span>All skills:</span>
        <input
          type="checkbox"
          checked={effectiveAllSkills}
          disabled={!hasUsedSkills}
          onChange={(event) => {
            onToggleAll(event.target.checked);
          }}
        />
      </label>
    </div>
  );
}

export { EnchantSkillRow };
