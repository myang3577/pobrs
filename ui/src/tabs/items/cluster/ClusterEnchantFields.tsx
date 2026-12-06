// Inline handlers are idiomatic React; zero count checks read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly crafter state.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ClusterCrafterState } from "./use-cluster-crafter";
import type { JSX } from "react";
import { filterClusterSkills } from "./cluster-helpers";
import { useMemo } from "react";

interface ClusterEnchantFieldsProps {
  readonly crafter: ClusterCrafterState;
  readonly disabled: boolean;
  readonly skillSearch: string;
  readonly onSkillSearchChange: (value: string) => void;
}

/** Searchable cluster jewel enchantment skill selector with live enchant summary. */
function ClusterEnchantFields({
  crafter,
  disabled,
  skillSearch,
  onSkillSearchChange,
}: ClusterEnchantFieldsProps): JSX.Element {
  const jewel = crafter.selectedJewel;
  const filteredSkills = useMemo(
    () => filterClusterSkills(jewel?.skills ?? [], skillSearch),
    [jewel, skillSearch],
  );

  function handleSearchChange(nextSearch: string): void {
    onSkillSearchChange(nextSearch);
    const nextMatches = filterClusterSkills(jewel?.skills ?? [], nextSearch);
    const [first] = nextMatches;
    if (first !== undefined && !nextMatches.some((skill) => skill.id === crafter.skillId)) {
      crafter.selectSkill(first.id);
    }
  }

  return (
    <div className="craft-subsection">
      <div className="craft-row">
        <label className="field">
          Search enchantment
          <input
            type="search"
            aria-label="Search enchantment skill"
            placeholder="Search enchantment..."
            value={skillSearch}
            disabled={disabled}
            onChange={(event) => {
              handleSearchChange(event.target.value);
            }}
          />
        </label>
        <label className="field">
          Enchantment skill
          <select
            aria-label="Enchantment skill"
            value={crafter.skillId}
            disabled={disabled || filteredSkills.length === 0}
            onChange={(event) => {
              crafter.selectSkill(event.target.value);
            }}
          >
            {filteredSkills.map((skill) => (
              <option key={skill.id} value={skill.id}>
                {skill.name}
              </option>
            ))}
          </select>
        </label>
      </div>
      {crafter.selectedSkill !== undefined && crafter.selectedSkill.enchant.length > 0 && (
        <p className="muted item-control-hint" aria-label="Selected enchantment text">
          {crafter.selectedSkill.enchant.join(" · ")}
        </p>
      )}
    </div>
  );
}

export { ClusterEnchantFields };
