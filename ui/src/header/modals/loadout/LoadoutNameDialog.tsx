// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, ReactNode } from "react";
import { Modal } from "../Modal";
import { useState } from "react";

const MAX_NAME_LENGTH = 100;

interface LoadoutNameDialogProps {
  readonly title: string;
  readonly defaultName: string;
  readonly existingNames: ReadonlySet<string>;
  readonly busy: boolean;
  readonly error: string | undefined;
  readonly children?: ReactNode;
  readonly onSave: (name: string) => Promise<void>;
  readonly onCancel: () => void;
}

/** Popup asking for a loadout name (`New Loadout`, `Rename Loadout`, `Copy Loadout`, or custom). */
function LoadoutNameDialog({
  title,
  defaultName,
  existingNames,
  busy,
  error,
  children,
  onSave,
  onCancel,
}: LoadoutNameDialogProps): JSX.Element {
  const [name, setName] = useState(defaultName);
  const trimmed = name.trim();
  const valid = trimmed !== "" && !existingNames.has(trimmed);

  return (
    <Modal title={title} onClose={onCancel}>
      <form
        className="loadout-dialog-form"
        onSubmit={(event) => {
          event.preventDefault();
          if (valid && !busy) {
            void onSave(trimmed);
          }
        }}
      >
        <label className="field">
          Enter name for this loadout:
          <input
            type="text"
            aria-label="Enter name for this loadout"
            maxLength={MAX_NAME_LENGTH}
            value={name}
            disabled={busy}
            onChange={(event) => {
              setName(event.target.value);
            }}
          />
        </label>
        {children}
        {error !== undefined && (
          <p role="alert" className="banner error">
            {error}
          </p>
        )}
        <div className="modal-actions">
          <button type="submit" disabled={!valid || busy}>
            Save
          </button>
          <button type="button" disabled={busy} onClick={onCancel}>
            Cancel
          </button>
        </div>
      </form>
    </Modal>
  );
}

export { LoadoutNameDialog };
