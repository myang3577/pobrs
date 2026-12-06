// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Null mirrors Rust Option<String> IPC parameters for optional set titles.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { DuplicateSetInput, NamedSetSummary, SetKind } from "../../backend/types";
import type { JSX } from "react";
import { SetRenameForm } from "./SetRenameForm";
import { useState } from "react";

interface SetSelectorProps {
  /** Which set collection this selector manages. */
  readonly kind: SetKind;
  /** Accessible name, for example `Item Set`. */
  readonly label: string;
  readonly sets: readonly NamedSetSummary[];
  readonly active: number;
  readonly onSelect: (id: number) => Promise<boolean>;
  readonly onCreate: (kind: SetKind, title: string | null, activate: boolean) => Promise<boolean>;
  readonly onDuplicate: (input: DuplicateSetInput) => Promise<boolean>;
  readonly onRename: (kind: SetKind, setId: number, title: string) => Promise<boolean>;
  readonly onDelete: (kind: SetKind, setId: number) => Promise<boolean>;
}

/** Selector and CRUD bar for tree specs or build sets. Hidden when the build has none. */
function SetSelector({
  kind,
  label,
  sets,
  active,
  onSelect,
  onCreate,
  onDuplicate,
  onRename,
  onDelete,
}: SetSelectorProps): JSX.Element | undefined {
  const [renaming, setRenaming] = useState(false);

  if (sets.length === 0) {
    return undefined;
  }

  const activeSet = sets.find((set) => set.id === active) ?? sets[0];
  const activeTitle = activeSet?.title ?? "";

  return (
    <div className="set-selector-bar">
      <label className="set-selector">
        {label}
        <select
          value={active}
          onChange={(event) => {
            setRenaming(false);
            void onSelect(Number(event.target.value));
          }}
        >
          {sets.map((set) => (
            <option key={set.id} value={set.id}>
              {set.title}
            </option>
          ))}
        </select>
      </label>
      {renaming && (
        <SetRenameForm
          key={`${active}:${activeTitle}`}
          label={label}
          initialTitle={activeTitle}
          onSubmit={async (title) => onRename(kind, active, title)}
          onCancel={() => {
            setRenaming(false);
          }}
        />
      )}
      {!renaming && (
        <div className="set-actions">
          <button
            type="button"
            aria-label={`New ${label}`}
            onClick={() => {
              void onCreate(kind, null, true);
            }}
          >
            New
          </button>
          <button
            type="button"
            aria-label={`Copy ${label}`}
            onClick={() => {
              void onDuplicate({ activate: true, kind, setId: active, title: null });
            }}
          >
            Copy
          </button>
          <button
            type="button"
            aria-label={`Rename ${label}`}
            onClick={() => {
              setRenaming(true);
            }}
          >
            Rename
          </button>
          <button
            type="button"
            aria-label={`Delete ${label}`}
            disabled={sets.length <= 1}
            onClick={() => {
              void onDelete(kind, active);
            }}
          >
            Delete
          </button>
        </div>
      )}
    </div>
  );
}

export { SetSelector };
export type { SetSelectorProps };
