// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ConfigValue } from "../../../backend/types";
import type { JSX } from "react";
import { useState } from "react";

type NewOptionType = ConfigValue["type"];

const TYPE_LABELS: readonly { readonly type: NewOptionType; readonly label: string }[] = [
  { label: "Boolean", type: "bool" },
  { label: "Number", type: "number" },
  { label: "String", type: "text" },
];

interface AddConfigOptionFormProps {
  readonly disabled: boolean;
  readonly onAdd: (name: string, value: ConfigValue) => Promise<boolean>;
}

/** The config value of the form fields, or the reason the fields are not valid. */
function parseNewOption(
  name: string,
  type: NewOptionType,
  raw: string,
): ConfigValue | { readonly error: string } {
  if (name.trim() === "") {
    return { error: "Enter a config key." };
  }
  if (type === "bool") {
    return { type, value: raw === "true" };
  }
  if (type === "number") {
    const value = Number(raw);
    if (raw.trim() === "" || !Number.isFinite(value)) {
      return { error: "Enter a number." };
    }
    return { type, value };
  }
  return { type, value: raw };
}

function initialValueOf(type: NewOptionType): string {
  if (type === "bool") {
    return "true";
  }
  return "";
}

function inputModeOf(type: NewOptionType): "decimal" | "text" {
  if (type === "number") {
    return "decimal";
  }
  return "text";
}

/** Adds any PoB config input by key, for options that have no dedicated control. */
function AddConfigOptionForm({ disabled, onAdd }: AddConfigOptionFormProps): JSX.Element {
  const [name, setName] = useState("");
  const [type, setType] = useState<NewOptionType>("bool");
  const [raw, setRaw] = useState(initialValueOf("bool"));
  const [error, setError] = useState("");

  async function submit(): Promise<void> {
    const parsed = parseNewOption(name, type, raw);
    if ("error" in parsed) {
      setError(parsed.error);
      return;
    }
    setError("");
    if (await onAdd(name.trim(), parsed)) {
      setName("");
      setRaw(initialValueOf(type));
    }
  }

  return (
    <form
      aria-label="Add config option"
      className="form-row"
      onSubmit={(event) => {
        event.preventDefault();
        void submit();
      }}
    >
      <label>
        Config key
        <input
          type="text"
          value={name}
          disabled={disabled}
          onChange={(event) => {
            setName(event.target.value);
          }}
        />
      </label>
      <label>
        Type
        <select
          value={type}
          disabled={disabled}
          onChange={(event) => {
            const next = TYPE_LABELS.find((entry) => entry.type === event.target.value)?.type;
            if (next !== undefined) {
              setType(next);
              setRaw(initialValueOf(next));
            }
          }}
        >
          {TYPE_LABELS.map((entry) => (
            <option key={entry.type} value={entry.type}>
              {entry.label}
            </option>
          ))}
        </select>
      </label>
      <label>
        Initial value
        {type === "bool" && (
          <select
            value={raw}
            disabled={disabled}
            onChange={(event) => {
              setRaw(event.target.value);
            }}
          >
            <option value="true">true</option>
            <option value="false">false</option>
          </select>
        )}
        {type !== "bool" && (
          <input
            type="text"
            inputMode={inputModeOf(type)}
            value={raw}
            disabled={disabled}
            onChange={(event) => {
              setRaw(event.target.value);
            }}
          />
        )}
      </label>
      <button type="submit" disabled={disabled}>
        Add
      </button>
      {error !== "" && (
        <p role="alert" className="banner error">
          {error}
        </p>
      )}
    </form>
  );
}

export { AddConfigOptionForm };
