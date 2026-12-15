// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { hasSeparator, joinPath } from "../list-rules";
import { useEffect, useRef, useState } from "react";
import { BUILDS_FOLDER_NAME } from "../list/FolderPath";
import type { JSX } from "react";
import { NameHint } from "./NameHint";

interface EntryFormProps {
  /** Accessible name of the form: the title of the upstream popup, for example `Rename Build`. */
  readonly title: string;
  /** Label of the name box. */
  readonly nameLabel: string;
  readonly initialName: string;
  readonly initialFolder: string;
  /** Paths of the folders that the entry can go into. */
  readonly folders: readonly string[];
  readonly busy: boolean;
  readonly onSubmit: (path: string) => void;
  readonly onCancel: () => void;
}

/** The name and the folder of a saved build or folder, for a rename or a copy. */
function EntryForm({
  title,
  nameLabel,
  initialName,
  initialFolder,
  folders,
  busy,
  onSubmit,
  onCancel,
}: EntryFormProps): JSX.Element {
  const [name, setName] = useState(initialName);
  const [folder, setFolder] = useState(initialFolder);
  const nameRef = useRef<HTMLInputElement>(null);
  useEffect(() => {
    nameRef.current?.select();
  }, []);
  const path = joinPath(folder, name.trim());
  const separated = hasSeparator(name);
  const unchanged = path === joinPath(initialFolder, initialName);
  return (
    <form
      className="builds-entry-form"
      aria-label={title}
      onSubmit={(event) => {
        event.preventDefault();
        onSubmit(path);
      }}
    >
      <label>
        {nameLabel}
        <input
          ref={nameRef}
          type="text"
          value={name}
          onChange={(event) => {
            setName(event.target.value);
          }}
        />
      </label>
      <label>
        Folder
        <select
          value={folder}
          onChange={(event) => {
            setFolder(event.target.value);
          }}
        >
          <option value="">{BUILDS_FOLDER_NAME}</option>
          {folders.map((candidate) => (
            <option key={candidate} value={candidate}>
              {candidate}
            </option>
          ))}
        </select>
      </label>
      <button type="submit" disabled={busy || unchanged || separated || name.trim() === ""}>
        Save
      </button>
      <button type="button" onClick={onCancel}>
        Cancel
      </button>
      {separated && <NameHint />}
    </form>
  );
}

export { EntryForm };
