// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// The select field is a small local component of the option field.
/* oxlint-disable react/no-multi-comp */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ChoiceOption } from "../../header/game-metadata";
import { ChoiceSelect } from "./ChoiceSelect";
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

const NO_CHOICES: readonly ChoiceOption[] = [];

/** A `select` option. A missing value shows the first choice, the upstream default. */
function SelectOptionField({ option, value, onChange }: ConfigOptionFieldProps): JSX.Element {
  const choices = option.choices ?? NO_CHOICES;
  const [first] = choices;
  return (
    <ChoiceSelect
      label={option.label}
      options={choices}
      value={value ?? first?.value ?? ""}
      onChange={(next) => {
        void onChange(option.name, { type: "text", value: next });
      }}
    />
  );
}

function numericInputValue(name: string, value: string | undefined): string {
  if (name === "conditionStationary") {
    if (value === "true") {
      return "1";
    }
    if (value === "false") {
      return "";
    }
  }
  return value ?? "";
}

/** One dedicated boolean, select, or clearable numeric config option control. */
function ConfigOptionField({
  option,
  value,
  onChange,
  onRemove,
}: ConfigOptionFieldProps): JSX.Element {
  if (option.kind === "select") {
    return (
      <SelectOptionField option={option} value={value} onChange={onChange} onRemove={onRemove} />
    );
  }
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
  const saved = numericInputValue(option.name, value);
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
