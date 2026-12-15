// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { hasSeparator, joinPath } from "../list-rules";
import type { JSX } from "react";
import { NameHint } from "./NameHint";
import { useFocusOnOpen } from "./use-focus-on-open";
import { useState } from "react";

interface NewFolderFormProps {
  /** The open folder, where the new folder goes. */
  readonly folder: string;
  readonly busy: boolean;
  /** Creates a folder at the path. */
  readonly onCreate: (path: string) => void;
  readonly onCancel: () => void;
}

/** The New Folder popup of upstream `main:OpenNewFolderPopup`. */
function NewFolderForm({ folder, busy, onCreate, onCancel }: NewFolderFormProps): JSX.Element {
  const [name, setName] = useState("");
  const nameRef = useFocusOnOpen<HTMLInputElement>();
  const trimmed = name.trim();
  const separated = hasSeparator(trimmed);
  return (
    <form
      className="builds-entry-form"
      aria-label="New Folder"
      onSubmit={(event) => {
        event.preventDefault();
        onCreate(joinPath(folder, trimmed));
      }}
    >
      <label>
        Enter folder name:
        <input
          ref={nameRef}
          type="text"
          value={name}
          onChange={(event) => {
            setName(event.target.value);
          }}
        />
      </label>
      <button type="submit" disabled={busy || trimmed === "" || separated}>
        Create
      </button>
      <button
        type="button"
        onClick={() => {
          onCancel();
        }}
      >
        Cancel
      </button>
      {separated && <NameHint />}
    </form>
  );
}

export { NewFolderForm };
