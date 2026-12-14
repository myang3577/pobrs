// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// The control of each option kind is a small local component.
/* oxlint-disable react/no-multi-comp */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Choices mirror the JSON of the backend, which has null for no boss damage type.
/* oxlint-disable unicorn/no-null */

import type { ConfigChoice, ConfigOption, ConfigScalar } from "../../../backend/types/config";
import { ConfigListSelect } from "./list/ConfigListSelect";
import { ConfigNumberInput } from "../ConfigNumberInput";
import type { JSX } from "react";
import type { OptionRow } from "./options";
import { useId } from "react";

const NON_NEGATIVE = 0;

interface OptionControlProps extends OptionRow {
  /** Hides the label on screen, where a column shows it. Screen readers still read it. */
  readonly hideLabel?: boolean | undefined;
  /** Locks a list, such as the enemy damage type of a boss skill preset. */
  readonly disabled?: boolean | undefined;
  /** Receives the list entry under the pointer, or `undefined` when the list closes. */
  readonly onPointChoice?: ((choice: ConfigChoice | undefined) => void) | undefined;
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

const NOT_SET: ConfigChoice = { boss_damage_type: null, label: "Not set", tooltip: "", value: "" };

/** The label text, hidden on screen when `hidden`. */
function LabelText({
  id,
  text,
  hidden,
}: {
  readonly id?: string;
  readonly text: string;
  readonly hidden: boolean;
}): JSX.Element {
  if (hidden) {
    return (
      <span id={id} className="visually-hidden">
        {text}
      </span>
    );
  }
  return <span id={id}>{text}</span>;
}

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
    choices.push({ boss_damage_type: null, label: value.shown, tooltip: "", value: value.shown });
  }
  return choices;
}

function ListControl({
  disabled = false,
  option,
  value,
  hideLabel = false,
  onChange,
  onPointChoice,
}: Omit<OptionControlProps, "onClear">): JSX.Element {
  const labelId = useId();
  const choices = listChoices({ option, value });
  return (
    <div className="field">
      <LabelText id={labelId} text={option.label} hidden={hideLabel} />
      <ConfigListSelect
        labelId={labelId}
        choices={choices}
        selected={choices.findIndex((choice) => String(choice.value) === value.shown)}
        disabled={disabled}
        onSelect={(choice) => {
          void onChange(choice.value);
        }}
        onPoint={onPointChoice}
      />
    </div>
  );
}

function NumberControl({
  option,
  value,
  hideLabel = false,
  onChange,
  onClear,
}: OptionControlProps): JSX.Element {
  return (
    <div className="field">
      <LabelText text={option.label} hidden={hideLabel} />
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

/** The control of a config option: a checkbox, a drop-down list, or a number field. */
function OptionControl(props: OptionControlProps): JSX.Element {
  const { option, value, hideLabel = false, onChange, onClear } = props;
  if (option.kind === "list") {
    return (
      <ListControl
        option={option}
        value={value}
        disabled={props.disabled}
        hideLabel={hideLabel}
        onChange={onChange}
        onPointChoice={props.onPointChoice}
      />
    );
  }
  if (option.kind !== "check") {
    return (
      <NumberControl
        option={option}
        value={value}
        hideLabel={hideLabel}
        onChange={onChange}
        onClear={onClear}
      />
    );
  }
  return (
    <label className="check">
      <LabelText text={option.label} hidden={hideLabel} />
      <input
        type="checkbox"
        checked={value.shown === "true"}
        onChange={(event) => {
          void onChange(event.target.checked);
        }}
      />
    </label>
  );
}

export { OptionControl };
