// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import { useState } from "react";

interface ConfigNumberInputProps {
  readonly name: string;
  readonly value: string;
  readonly onCommit: (value: number) => Promise<void>;
}

/**
 * Number field of a config option. It sends the value on blur or Enter, not on each key press.
 * The parent sets a new `key` when the saved value changes, which resets the draft.
 */
function ConfigNumberInput({ name, value, onCommit }: ConfigNumberInputProps): JSX.Element {
  const [draft, setDraft] = useState(value);
  function commit(): void {
    const parsed = Number(draft);
    if (draft.trim() !== "" && Number.isFinite(parsed) && String(parsed) !== value) {
      void onCommit(parsed);
    }
  }
  return (
    <input
      type="number"
      aria-label={name}
      value={draft}
      onChange={(event) => {
        setDraft(event.target.value);
      }}
      onBlur={commit}
      onKeyDown={(event) => {
        if (event.key === "Enter") {
          commit();
        }
      }}
    />
  );
}

export { ConfigNumberInput };
