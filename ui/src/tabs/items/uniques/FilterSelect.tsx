// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry readonly options.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { FilterOption } from "./unique-filters";
import type { JSX } from "react";

interface FilterSelectProps<TValue extends string> {
  readonly label: string;
  readonly options: readonly FilterOption<TValue>[];
  readonly value: TValue;
  readonly onChange: (value: TValue) => void;
}

/** A drop-down of one filter. */
function FilterSelect<TValue extends string>({
  label,
  options,
  value,
  onChange,
}: FilterSelectProps<TValue>): JSX.Element {
  return (
    <select
      aria-label={label}
      value={value}
      onChange={(event) => {
        const option = options.find((entry) => entry.value === event.target.value);
        if (option !== undefined) {
          onChange(option.value);
        }
      }}
    >
      {options.map((option) => (
        <option key={option.value} value={option.value}>
          {option.label}
        </option>
      ))}
    </select>
  );
}

export { FilterSelect };
