// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry readonly craft state.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ItemClusterState, ItemCraftPatch } from "../../../../../backend/types";
import type { JSX } from "react";
import { useState } from "react";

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
  const [draft, setDraft] = useState({
    committed: cluster.passive_count,
    value: cluster.passive_count,
  });
  let passiveCount = cluster.passive_count;
  if (draft.committed === cluster.passive_count) {
    passiveCount = draft.value;
  } else {
    setDraft({ committed: cluster.passive_count, value: cluster.passive_count });
  }

  function enchant(skill: string, count: number): void {
    void onPatch({ cluster: { passive_count: count, skill_id: skill } });
  }

  function commitCount(): void {
    if (!disabled && skillId !== NO_SKILL && passiveCount !== cluster.passive_count) {
      enchant(skillId, passiveCount);
    }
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
          value={passiveCount}
          disabled={disabled || skillId === NO_SKILL}
          onChange={(event) => {
            setDraft({ committed: cluster.passive_count, value: Number(event.target.value) });
          }}
          onPointerUp={commitCount}
          onKeyUp={commitCount}
          onBlur={commitCount}
        />
      </label>
    </div>
  );
}

export { ClusterSection };
