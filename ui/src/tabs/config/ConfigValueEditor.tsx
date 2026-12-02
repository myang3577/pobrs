// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ConfigValue, ConfigView } from "../../backend/types";
import { ConfigNumberInput } from "./ConfigNumberInput";
import type { JSX } from "react";

interface ConfigValueEditorProps {
  readonly input: ConfigView;
  readonly onChange: (name: string, value: ConfigValue) => Promise<boolean>;
}

/** The editor of one config value. Text values are read-only. */
function ConfigValueEditor({ input, onChange }: ConfigValueEditorProps): JSX.Element {
  if (input.kind === "bool") {
    return (
      <input
        type="checkbox"
        aria-label={`Toggle ${input.name}`}
        checked={input.value === "true"}
        onChange={(event) => {
          void onChange(input.name, { type: "bool", value: event.target.checked });
        }}
      />
    );
  }
  if (input.kind === "number") {
    return (
      <ConfigNumberInput
        key={`${input.name}:${input.value}`}
        name={input.name}
        value={input.value}
        onCommit={async (value) => onChange(input.name, { type: "number", value })}
      />
    );
  }
  return <span>{input.value}</span>;
}

export { ConfigValueEditor };
