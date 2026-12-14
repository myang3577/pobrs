// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry readonly craft state.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ItemClusterState, ItemCraftPatch } from "../../../../../backend/types";
import type { JSX } from "react";

interface ClusterSectionProps {
  readonly cluster: ItemClusterState;
  readonly disabled: boolean;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

const NO_SKILL = "";

/**
 * The enchantment skill drop-down and the "Added Passives:" slider of a cluster jewel (upstream
 * `displayItemClusterJewelSkill` and `displayItemClusterJewelNodeCount`).
 */
function ClusterSection({ cluster, disabled, onPatch }: ClusterSectionProps): JSX.Element {
  const skillId = cluster.skill_id ?? NO_SKILL;

  function enchant(skill: string, passiveCount: number): void {
    void onPatch({ cluster: { passive_count: passiveCount, skill_id: skill } });
  }

  return (
    <div className="craft-subsection" role="group" aria-label="Cluster jewel enchantments">
      <select
        aria-label="Cluster jewel skill"
        value={skillId}
        disabled={disabled}
        onChange={(event) => {
          enchant(event.target.value, cluster.passive_count);
        }}
      >
        {skillId === NO_SKILL && <option value={NO_SKILL}>Select a skill</option>}
        {cluster.skills.map((skill) => (
          <option key={skill.id} value={skill.id}>
            {skill.name}
          </option>
        ))}
      </select>
      <label className="item-control-row">
        <span>Added Passives:</span>
        <input
          type="range"
          aria-label="Added Passives"
          min={cluster.min_passives}
          max={cluster.max_passives}
          step={1}
          value={cluster.passive_count}
          disabled={disabled || skillId === NO_SKILL}
          onChange={(event) => {
            enchant(skillId, Number(event.target.value));
          }}
        />
      </label>
    </div>
  );
}

export { ClusterSection };
