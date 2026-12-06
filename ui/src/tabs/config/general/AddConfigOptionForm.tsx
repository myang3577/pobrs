// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useRef, useState } from "react";
import type { ConfigValue } from "../../../backend/types";
import type { JSX } from "react";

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

interface NewOptionFields {
  readonly name: string;
  readonly type: NewOptionType;
  readonly raw: string;
  readonly error: string;
  /** Whether an add runs. The fields stay locked until it ends. */
  readonly submitting: boolean;
  readonly setName: (name: string) => void;
  readonly setType: (type: NewOptionType) => void;
  readonly setRaw: (raw: string) => void;
  readonly submit: () => Promise<void>;
}

/** The fields of the add form. An edit clears the validation error. One add runs at a time. */
function useNewOptionFields(
  onAdd: (name: string, value: ConfigValue) => Promise<boolean>,
): NewOptionFields {
  const [name, setName] = useState("");
  const [type, setType] = useState<NewOptionType>("bool");
  const [raw, setRaw] = useState(initialValueOf("bool"));
  const [error, setError] = useState("");
  const [submitting, setSubmitting] = useState(false);
  // Blocks a second submit before the re-render that locks the fields.
  const submittingRef = useRef(false);

  async function add(value: ConfigValue): Promise<void> {
    submittingRef.current = true;
    setSubmitting(true);
    try {
      if (await onAdd(name.trim(), value)) {
        setName("");
        setRaw(initialValueOf(value.type));
      }
    } finally {
      submittingRef.current = false;
      setSubmitting(false);
    }
  }

  async function submit(): Promise<void> {
    if (submittingRef.current) {
      return;
    }
    const parsed = parseNewOption(name, type, raw);
    if ("error" in parsed) {
      setError(parsed.error);
      return;
    }
    setError("");
    await add(parsed);
  }

  return {
    error,
    name,
    raw,
    setName: (next) => {
      setError("");
      setName(next);
    },
    setRaw: (next) => {
      setError("");
      setRaw(next);
    },
    setType: (next) => {
      setError("");
      setType(next);
      setRaw(initialValueOf(next));
    },
    submit,
    submitting,
    type,
  };
}

/** Adds any PoB config input by key, for options that have no dedicated control. */
function AddConfigOptionForm({ disabled, onAdd }: AddConfigOptionFormProps): JSX.Element {
  const { name, type, raw, error, submitting, setName, setType, setRaw, submit } =
    useNewOptionFields(onAdd);
  const locked = disabled || submitting;

  return (
    <form
      aria-label="Add config option"
      aria-busy={submitting}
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
          disabled={locked}
          onChange={(event) => {
            setName(event.target.value);
          }}
        />
      </label>
      <label>
        Type
        <select
          value={type}
          disabled={locked}
          onChange={(event) => {
            const next = TYPE_LABELS.find((entry) => entry.type === event.target.value)?.type;
            if (next !== undefined) {
              setType(next);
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
            disabled={locked}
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
            disabled={locked}
            onChange={(event) => {
              setRaw(event.target.value);
            }}
          />
        )}
      </label>
      <button type="submit" disabled={locked}>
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
