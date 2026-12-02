// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import { useState } from "react";

interface CustomModifiersProps {
  /** The `customMods` text of the build. The parent sets a new `key` when it changes. */
  readonly saved: string;
  readonly disabled: boolean;
  readonly onApply: (text: string) => Promise<boolean>;
}

/** Editor of the custom modifier lines. One modifier line for each text line. */
function CustomModifiers({ saved, disabled, onApply }: CustomModifiersProps): JSX.Element {
  const [draft, setDraft] = useState(saved);
  return (
    <fieldset className="config-group custom-mods" disabled={disabled}>
      <legend>Custom modifiers</legend>
      <label>
        Custom modifier lines
        <textarea
          rows={5}
          value={draft}
          placeholder={"+100 to maximum Life\n50% increased Fire Damage"}
          onChange={(event) => {
            setDraft(event.target.value);
          }}
        />
      </label>
      <button
        type="button"
        disabled={draft === saved}
        onClick={() => {
          void onApply(draft);
        }}
      >
        Apply modifiers
      </button>
    </fieldset>
  );
}

export { CustomModifiers };
