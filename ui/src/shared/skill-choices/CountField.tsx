// Null clears the count, and the bounds read clearer as literals.
/* oxlint-disable unicorn/no-null */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import { ConfigNumberInput } from "../../tabs/config/ConfigNumberInput";
import type { JSX } from "react";

interface CountFieldProps {
  readonly label: string;
  readonly ariaLabel: string;
  readonly value: string;
  readonly onCommit: (value: number | null) => Promise<boolean>;
}

/** Number of stages or mines. An empty box removes the number of the user. */
function CountField({ label, ariaLabel, value, onCommit }: CountFieldProps): JSX.Element {
  return (
    <label className="header-field">
      <span>{label}</span>
      <ConfigNumberInput
        key={value}
        name={ariaLabel}
        className="gem-number"
        value={value}
        min={0}
        max={999}
        integer
        placeholder="—"
        onCommit={onCommit}
        onClear={async () => onCommit(null)}
      />
    </label>
  );
}

export { CountField };
