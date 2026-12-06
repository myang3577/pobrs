// Inline handlers are idiomatic React; zero/one numeric defaults read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly crafter state.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ChangeEvent, JSX } from "react";
import type { ClusterCrafterState } from "./use-cluster-crafter";
import { ClusterEnchantFields } from "./ClusterEnchantFields";
import { socketOptionsFor } from "./cluster-helpers";
import { useMemo } from "react";

interface ClusterBaseFieldsProps {
  readonly crafter: ClusterCrafterState;
  readonly disabled: boolean;
  readonly skillSearch: string;
  readonly onSkillSearchChange: (value: string) => void;
}

function formatSocketCount(count: number): string {
  if (count === 1) {
    return "1 socket";
  }
  return `${count} sockets`;
}

/** Size, passive count, jewel socket count, and enchantment skill selectors. */
function ClusterBaseFields({
  crafter,
  disabled,
  skillSearch,
  onSkillSearchChange,
}: ClusterBaseFieldsProps): JSX.Element {
  const jewel = crafter.selectedJewel;
  const socketCounts = useMemo(() => socketOptionsFor(jewel), [jewel]);

  function handlePassiveInput(event: ChangeEvent<HTMLInputElement>): void {
    crafter.setPassiveCount(event.target.valueAsNumber);
  }

  return (
    <>
      <div className="craft-row">
        <label className="field">
          Size
          <select
            aria-label="Cluster jewel size"
            value={crafter.baseName}
            disabled={disabled}
            onChange={(event) => {
              onSkillSearchChange("");
              crafter.selectBase(event.target.value);
            }}
          >
            {crafter.catalog?.jewels.map((entry) => (
              <option key={entry.base_name} value={entry.base_name}>
                {entry.base_name}
              </option>
            ))}
          </select>
        </label>
        {jewel !== undefined && (
          <label className="field">
            Passive skills ({jewel.min_nodes}–{jewel.max_nodes})
            <div className="craft-row">
              <input
                type="range"
                aria-label="Passive skill count slider"
                min={jewel.min_nodes}
                max={jewel.max_nodes}
                value={crafter.passiveCount}
                disabled={disabled}
                onChange={handlePassiveInput}
              />
              <input
                type="number"
                aria-label="Passive skill count"
                className="gem-number"
                value={crafter.passiveCount}
                min={jewel.min_nodes}
                max={jewel.max_nodes}
                disabled={disabled}
                onChange={handlePassiveInput}
              />
            </div>
          </label>
        )}
        <label className="field">
          Jewel sockets
          <select
            aria-label="Jewel sockets"
            disabled={disabled || socketCounts.length <= 1}
            value={String(crafter.sockets)}
            onChange={(event) => {
              crafter.setSockets(Math.trunc(Number(event.target.value)));
            }}
          >
            {socketCounts.map((count) => (
              <option key={count} value={String(count)}>
                {formatSocketCount(count)}
              </option>
            ))}
          </select>
        </label>
      </div>
      <ClusterEnchantFields
        crafter={crafter}
        disabled={disabled}
        skillSearch={skillSearch}
        onSkillSearchChange={onSkillSearchChange}
      />
    </>
  );
}

export { ClusterBaseFields };
