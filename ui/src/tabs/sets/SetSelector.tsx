// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Null mirrors Rust Option<String> IPC parameters for optional set titles.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { DuplicateSetInput, NamedSetSummary, SetKind } from "../../backend/types";
import { ConfirmButton } from "../../shared/confirm-button/ConfirmButton";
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
  /** Moves a set between two 1-based positions. Absent when the order is fixed. */
  readonly onMove?: ((kind: SetKind, from: number, to: number) => Promise<boolean>) | undefined;
  /** Whether a delete asks first. */
  readonly confirmDelete?: boolean | undefined;
  /** The last entry of the list, which opens a manager of the sets instead of a set. */
  readonly manage?: { readonly label: string; readonly onOpen: () => void } | undefined;
}

/** The value of the manager entry. Set IDs are positive. */
const MANAGE_VALUE = "manage";

/** Activates the chosen set, or opens the manager from its entry. */
function selectValue(
  value: string,
  onSelect: SetSelectorProps["onSelect"],
  manage: SetSelectorProps["manage"],
): void {
  if (value === MANAGE_VALUE) {
    manage?.onOpen();
    return;
  }
  void onSelect(Number(value));
}

/** The buttons that move the active set one position. A set ID is not its position. */
function renderMoveButtons(
  { active, kind, label, sets }: Pick<SetSelectorProps, "active" | "kind" | "label" | "sets">,
  onMove: NonNullable<SetSelectorProps["onMove"]>,
): JSX.Element {
  const position = sets.findIndex((set) => set.id === active) + 1;
  return (
    <>
      <button
        type="button"
        aria-label={`Move ${label} up`}
        disabled={position <= 1}
        onClick={() => {
          void onMove(kind, position, position - 1);
        }}
      >
        ↑
      </button>
      <button
        type="button"
        aria-label={`Move ${label} down`}
        disabled={position < 1 || position >= sets.length}
        onClick={() => {
          void onMove(kind, position, position + 1);
        }}
      >
        ↓
      </button>
    </>
  );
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
  onMove,
  confirmDelete = false,
  manage,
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
            selectValue(event.target.value, onSelect, manage);
          }}
        >
          {sets.map((set) => (
            <option key={set.id} value={set.id}>
              {set.title}
            </option>
          ))}
          {manage !== undefined && <option value={MANAGE_VALUE}>{manage.label}</option>}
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
          {onMove !== undefined && renderMoveButtons({ active, kind, label, sets }, onMove)}
          <ConfirmButton
            key={`${active}:${activeTitle}`}
            label="Delete"
            ariaLabel={`Delete ${label}`}
            confirmLabel="Confirm Delete?"
            confirmAriaLabel={`Confirm delete ${label}`}
            needsConfirm={confirmDelete}
            disabled={sets.length <= 1}
            onConfirm={() => {
              void onDelete(kind, active);
            }}
          />
        </div>
      )}
    </div>
  );
}

export { SetSelector };
export type { SetSelectorProps };
