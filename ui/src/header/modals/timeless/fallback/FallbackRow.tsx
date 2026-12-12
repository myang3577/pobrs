// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import type { TimelessModFilter } from "../../../../backend/types";

type FallbackFilter = Required<TimelessModFilter>;

function weightText(weight: number): string {
  if (Number.isNaN(weight)) {
    return "";
  }
  return String(weight);
}

/** One passive of the `Fallback Nodes` list: its weight and its removal. */
function FallbackRow({
  name,
  filter,
  onWeight,
  onRemove,
}: {
  readonly name: string;
  readonly filter: FallbackFilter;
  readonly onWeight: (weight: number) => void;
  readonly onRemove: () => void;
}): JSX.Element {
  return (
    <li className="timeless-filter">
      <span>{name}</span>
      <label>
        Weight
        <input
          type="number"
          step="any"
          aria-label={`Fallback weight for ${name}`}
          value={weightText(filter.weight)}
          onChange={(event) => {
            onWeight(event.currentTarget.valueAsNumber);
          }}
        />
      </label>
      <button type="button" aria-label={`Remove fallback ${name}`} onClick={onRemove}>
        Remove
      </button>
    </li>
  );
}

export { FallbackRow };
export type { FallbackFilter };
