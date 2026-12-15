// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";

interface HeaderOption {
  readonly value: string;
  readonly label: string;
}

interface HeaderSelectProps {
  readonly label: string;
  /** Hides the label on screen. Screen readers still read it. */
  readonly hideLabel?: boolean;
  readonly ariaLabel: string;
  readonly value: string;
  readonly disabled?: boolean;
  readonly title?: string | undefined;
  readonly options: readonly HeaderOption[];
  readonly onChange: (nextValue: string) => void;
}

function labelClass(hidden: boolean): string | undefined {
  if (hidden) {
    return "visually-hidden";
  }
  return undefined;
}

/** Labeled select control in the header bar. */
function HeaderSelect({
  label,
  hideLabel = false,
  ariaLabel,
  value,
  disabled,
  title,
  options,
  onChange,
}: HeaderSelectProps): JSX.Element {
  return (
    <label className="header-field" title={title}>
      <span className={labelClass(hideLabel)}>{label}</span>
      <select
        aria-label={ariaLabel}
        disabled={disabled}
        value={value}
        onChange={(event) => {
          onChange(event.target.value);
        }}
      >
        {options.map((opt) => (
          <option key={opt.value} value={opt.value}>
            {opt.label}
          </option>
        ))}
      </select>
    </label>
  );
}

export { HeaderSelect };
