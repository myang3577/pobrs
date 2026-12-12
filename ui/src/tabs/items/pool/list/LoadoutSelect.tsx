// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import type { SetNames } from "./set-names";
import { loadoutOptions } from "./loadout-filter";

interface LoadoutSelectProps {
  readonly sets: SetNames;
  readonly value: string;
  readonly onChange: (loadout: string) => void;
}

/**
 * The loadout whose items the list shows, like the loadout filter of the PoB item list. `value`
 * is one of the options.
 */
function LoadoutSelect({ sets, value, onChange }: LoadoutSelectProps): JSX.Element {
  const options = loadoutOptions(sets);
  return (
    <select
      aria-label="Filter item pool by loadout"
      value={value}
      onChange={(event) => {
        onChange(event.target.value);
      }}
    >
      {options.map((option) => (
        <option key={option} value={option}>
          {option}
        </option>
      ))}
    </select>
  );
}

export { LoadoutSelect };
