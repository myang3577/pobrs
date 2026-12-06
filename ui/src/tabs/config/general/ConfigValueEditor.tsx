// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ConfigValue, ConfigView } from "../../../backend/types";
import { useRef, useState } from "react";
import { ConfigNumberInput } from "../ConfigNumberInput";
import type { JSX } from "react";

interface ConfigValueEditorProps {
  readonly input: ConfigView;
  readonly onChange: (name: string, value: ConfigValue) => Promise<boolean>;
}

/** The editor of one general config value: checkbox, number input, or editable text input. */
function ConfigValueEditor({ input, onChange }: ConfigValueEditorProps): JSX.Element {
  const [textDraft, setTextDraft] = useState(input.value);
  const pendingTextRef = useRef<string | undefined>(undefined);

  async function commitText(): Promise<void> {
    if (textDraft === input.value || pendingTextRef.current === textDraft) {
      return;
    }
    const submitted = textDraft;
    pendingTextRef.current = submitted;
    const saved = await onChange(input.name, { type: "text", value: submitted });
    if (pendingTextRef.current === submitted) {
      pendingTextRef.current = undefined;
    }
    if (!saved) {
      setTextDraft(input.value);
    }
  }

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
  return (
    <input
      type="text"
      aria-label={input.name}
      value={textDraft}
      onBlur={() => {
        void commitText();
      }}
      onChange={(event) => {
        setTextDraft(event.target.value);
      }}
      onKeyDown={(event) => {
        if (event.key === "Enter") {
          void commitText();
        }
      }}
    />
  );
}

export { ConfigValueEditor };
