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
const ONE = 1;

/** The enchantment skill and the number of added passives of a cluster jewel. */
function ClusterSection({ cluster, disabled, onPatch }: ClusterSectionProps): JSX.Element {
  const skillId = cluster.skill_id ?? NO_SKILL;
  const counts = Array.from(
    { length: cluster.max_passives - cluster.min_passives + ONE },
    (_value, offset) => cluster.min_passives + offset,
  );

  function enchant(skill: string, passiveCount: number): void {
    void onPatch({ cluster: { passive_count: passiveCount, skill_id: skill } });
  }

  return (
    <div className="craft-subsection" role="group" aria-label="Cluster jewel enchantments">
      <div className="craft-row">
        <label className="field">
          Enchantment skill
          <select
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
        </label>
        <label className="field">
          Added passives
          <select
            value={cluster.passive_count}
            disabled={disabled || skillId === NO_SKILL}
            onChange={(event) => {
              enchant(skillId, Number(event.target.value));
            }}
          >
            {counts.map((count) => (
              <option key={count} value={count}>
                {count}
              </option>
            ))}
          </select>
        </label>
      </div>
    </div>
  );
}

export { ClusterSection };
