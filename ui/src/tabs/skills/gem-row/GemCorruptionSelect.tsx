// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { GemCorruption } from "../../../backend/types/gems";
import type { JSX } from "react";

interface GemCorruptionSelectProps {
  readonly gemName: string;
  readonly corruption: GemCorruption;
  readonly onChange: (corruption: GemCorruption) => void;
}

const CORRUPTIONS: readonly { readonly value: GemCorruption; readonly label: string }[] = [
  { label: "Not Corrupted", value: "none" },
  { label: "+1 to Gem Level", value: "level_up" },
  { label: "Corrupted", value: "corrupted" },
  { label: "-1 to Gem Level", value: "level_down" },
];

/** The corruption of a PoE 2 gem. */
function GemCorruptionSelect({
  gemName,
  corruption,
  onChange,
}: GemCorruptionSelectProps): JSX.Element {
  return (
    <select
      aria-label={`Corruption of ${gemName}`}
      value={corruption}
      onChange={({ target }) => {
        const next = CORRUPTIONS.find(({ value }) => value === target.value);
        onChange(next?.value ?? "none");
      }}
    >
      {CORRUPTIONS.map(({ label, value }) => (
        <option key={value} value={value}>
          {label}
        </option>
      ))}
    </select>
  );
}

export { GemCorruptionSelect };
