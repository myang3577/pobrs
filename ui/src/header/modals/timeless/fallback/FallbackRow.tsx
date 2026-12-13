// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { FinderFilter } from "../saved/search-list";
import type { JSX } from "react";
import { MinimumWeightInput } from "../TimelessFilters";

function weightText(weight: number): string {
  if (Number.isNaN(weight)) {
    return "";
  }
  return String(weight);
}

/** A weight input of a fallback row. */
function weightInput(
  label: string,
  weight: number,
  onWeight: (weight: number) => void,
): JSX.Element {
  return (
    <input
      type="number"
      step="any"
      aria-label={label}
      value={weightText(weight)}
      onChange={(event) => {
        onWeight(event.currentTarget.valueAsNumber);
      }}
    />
  );
}

/**
 * One passive of the `Fallback Nodes` list: its weights and its removal. A jewel that rolls its
 * stats has a second weight.
 */
function FallbackRow({
  name,
  filter,
  rolls,
  onEdit,
  onRemove,
}: {
  readonly name: string;
  readonly filter: FinderFilter;
  readonly rolls: boolean;
  readonly onEdit: (patch: Partial<FinderFilter>) => void;
  readonly onRemove: () => void;
}): JSX.Element {
  return (
    <li className="timeless-filter">
      <span>{name}</span>
      <label>
        Weight
        {weightInput(`Fallback weight for ${name}`, filter.weight, (weight) => {
          onEdit({ weight });
        })}
      </label>
      {rolls && (
        <label>
          Second Weight
          {weightInput(`Fallback second weight for ${name}`, filter.second_weight, (weight) => {
            onEdit({ second_weight: weight });
          })}
        </label>
      )}
      <MinimumWeightInput
        label={`Fallback minimum node weight for ${name}`}
        value={filter.min_weight}
        onChange={(min_weight) => {
          onEdit({ min_weight });
        }}
      />
      <button type="button" aria-label={`Remove fallback ${name}`} onClick={onRemove}>
        Remove
      </button>
    </li>
  );
}

export { FallbackRow };
