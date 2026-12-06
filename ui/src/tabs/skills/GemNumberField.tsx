// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";

interface GemNumberFieldProps {
  readonly caption: string;
  readonly label: string;
  readonly min: number;
  readonly max: number;
  /** Hint text of an empty box, such as the default value. */
  readonly placeholder?: string;
  readonly value: string;
  readonly onChange: (value: string) => void;
}

/** Small labeled number box of the add gem form. */
function GemNumberField({
  caption,
  label,
  min,
  max,
  placeholder,
  value,
  onChange,
}: GemNumberFieldProps): JSX.Element {
  return (
    <label className="inline-num">
      <span>{caption}</span>
      <input
        type="number"
        min={min}
        max={max}
        aria-label={label}
        placeholder={placeholder}
        value={value}
        onChange={(event) => {
          onChange(event.target.value);
        }}
      />
    </label>
  );
}

export { GemNumberField };
