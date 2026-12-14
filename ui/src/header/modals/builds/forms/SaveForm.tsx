// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import { NameHint } from "./NameHint";
import { hasSeparator } from "../list-rules";
import { useState } from "react";

interface SaveFormProps {
  readonly initialName: string;
  /** Whether a save with the name makes another saved build of a build that has one. */
  readonly isSaveAs: (name: string) => boolean;
  readonly disabled: boolean;
  /** Resolves to whether the save succeeded. */
  readonly onSave: (name: string) => Promise<boolean>;
}

/** The form that saves the active build in the open folder. */
function SaveForm({ initialName, isSaveAs, disabled, onSave }: SaveFormProps): JSX.Element {
  const [name, setName] = useState(initialName);
  const trimmed = name.trim();
  const separated = hasSeparator(trimmed);
  async function submit(): Promise<void> {
    if (await onSave(trimmed)) {
      setName(trimmed);
    }
  }
  return (
    <form
      className="builds-save"
      onSubmit={(event) => {
        event.preventDefault();
        void submit();
      }}
    >
      <label>
        Build name
        <input
          type="text"
          value={name}
          onChange={(event) => {
            setName(event.target.value);
          }}
        />
      </label>
      <button type="submit" disabled={disabled || trimmed === "" || separated}>
        {isSaveAs(trimmed) && "Save As"}
        {!isSaveAs(trimmed) && "Save"}
      </button>
      {separated && <NameHint />}
    </form>
  );
}

export { SaveForm };
