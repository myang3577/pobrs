// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { ConfigNumberInput } from "./ConfigNumberInput";
import type { ConfigOption } from "./config-options";
import type { ConfigValue } from "../../backend/types";
import type { JSX } from "react";

interface ConfigOptionFieldProps {
  readonly option: ConfigOption;
  readonly value: string | undefined;
  readonly onChange: (name: string, value: ConfigValue) => Promise<boolean>;
  readonly onRemove: (name: string) => Promise<boolean>;
}

/** One dedicated boolean or clearable numeric config option control. */
function ConfigOptionField({
  option,
  value,
  onChange,
  onRemove,
}: ConfigOptionFieldProps): JSX.Element {
  if (option.kind === "bool") {
    return (
      <label className="check">
        <input
          type="checkbox"
          checked={value === "true"}
          onChange={(event) => {
            void onChange(option.name, { type: "bool", value: event.target.checked });
          }}
        />
        {option.label}
      </label>
    );
  }
  const saved = value ?? "";
  return (
    <div className="field">
      <span>{option.label}</span>
      <ConfigNumberInput
        key={`${option.name}:${saved}`}
        name={option.label}
        value={saved}
        min={option.min}
        integer={option.integer ?? false}
        onCommit={async (next) => onChange(option.name, { type: "number", value: next })}
        onClear={async () => onRemove(option.name)}
      />
    </div>
  );
}

export { ConfigOptionField };
