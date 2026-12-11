// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// The control of each option kind is a small local component.
/* oxlint-disable react/no-multi-comp */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ConfigChoice, ConfigOption, ConfigScalar } from "../../../backend/types/config";
import { ConfigNumberInput } from "../ConfigNumberInput";
import type { JSX } from "react";
import type { OptionRow } from "./options";

const NON_NEGATIVE = 0;

interface OptionControlProps extends OptionRow {
  readonly onChange: (value: ConfigScalar) => Promise<boolean>;
  /** Restores the default. */
  readonly onClear: () => Promise<boolean>;
}

/** The lowest value of a number field. */
function lowestNumber(option: ConfigOption): number | undefined {
  if (option.kind === "count" || option.kind === "float") {
    return NON_NEGATIVE;
  }
  return undefined;
}

const NOT_SET: ConfigChoice = { label: "Not set", tooltip: "", value: "" };

/**
 * The choices of a list. A list without a default has an entry that applies no choice, and a saved
 * value that is not a choice gets its own entry.
 */
function listChoices({ option, value }: OptionRow): readonly ConfigChoice[] {
  const choices = [...option.choices];
  if (option.default === null) {
    choices.unshift(NOT_SET);
  }
  if (!choices.some((choice) => String(choice.value) === value.shown)) {
    choices.push({ label: value.shown, tooltip: "", value: value.shown });
  }
  return choices;
}

function ListControl({
  option,
  value,
  onChange,
}: Omit<OptionControlProps, "onClear">): JSX.Element {
  const choices = listChoices({ option, value });
  return (
    <label>
      {option.label}
      <select
        value={value.shown}
        onChange={(event) => {
          const choice = choices[event.target.selectedIndex];
          if (choice !== undefined) {
            void onChange(choice.value);
          }
        }}
      >
        {choices.map((choice) => (
          <option
            key={String(choice.value)}
            value={String(choice.value)}
            title={choice.tooltip ?? undefined}
          >
            {choice.label}
          </option>
        ))}
      </select>
    </label>
  );
}

function NumberControl({ option, value, onChange, onClear }: OptionControlProps): JSX.Element {
  return (
    <div className="field">
      <span>{option.label}</span>
      <ConfigNumberInput
        key={value.shown}
        name={option.label}
        value={value.shown}
        placeholder={value.placeholder}
        min={lowestNumber(option)}
        integer={option.kind !== "float"}
        onCommit={onChange}
        onClear={onClear}
      />
    </div>
  );
}

/** The control of a config option: a checkbox, a select, or a number field. */
function OptionControl({ option, value, onChange, onClear }: OptionControlProps): JSX.Element {
  if (option.kind === "list") {
    return <ListControl option={option} value={value} onChange={onChange} />;
  }
  if (option.kind !== "check") {
    return <NumberControl option={option} value={value} onChange={onChange} onClear={onClear} />;
  }
  return (
    <label className="check">
      <input
        type="checkbox"
        checked={value.shown === "true"}
        onChange={(event) => {
          void onChange(event.target.checked);
        }}
      />
      {option.label}
    </label>
  );
}

export { OptionControl };
