// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// DOM events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";

interface CustomModifierFieldProps {
  readonly text: string;
  readonly onChange: (text: string) => void;
}

/** The "Modifier:" text box of the Custom source. */
function CustomModifierField({ text, onChange }: CustomModifierFieldProps): JSX.Element {
  return (
    <label className="item-control-row">
      <span>Modifier:</span>
      <input
        type="text"
        value={text}
        onChange={(event) => {
          onChange(event.target.value);
        }}
      />
    </label>
  );
}

export { CustomModifierField };
