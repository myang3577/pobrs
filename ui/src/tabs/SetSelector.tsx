// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import type { NamedSetSummary } from "../backend/types";

interface SetSelectorProps {
  /** Accessible name, for example `Item Set`. */
  readonly label: string;
  readonly sets: readonly NamedSetSummary[];
  readonly active: number;
  readonly onSelect: (id: number) => Promise<boolean>;
}

/** Compact select of the tree specs or sets of a build. Hidden when the build has none. */
function SetSelector({ label, sets, active, onSelect }: SetSelectorProps): JSX.Element | undefined {
  if (sets.length === 0) {
    return undefined;
  }
  return (
    <label className="set-selector">
      {label}
      <select
        value={active}
        onChange={(event) => {
          void onSelect(Number(event.target.value));
        }}
      >
        {sets.map((set) => (
          <option key={set.id} value={set.id}>
            {set.title}
          </option>
        ))}
      </select>
    </label>
  );
}

export { SetSelector };
export type { SetSelectorProps };
