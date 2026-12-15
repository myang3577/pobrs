// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// DOM events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { RARITIES, RARITY_LABELS, isRarity } from "./craft-item";
import { dialogItemText, editedText, rarityOf } from "./item-text";
import type { JSX } from "react";
import { Modal } from "../../../../header/modals/Modal";
import { useState } from "react";

const TEXT_ROWS = 24;

/** The title of the dialog, as upstream names it. */
function dialogTitle(creating: boolean): string {
  if (creating) {
    return "Create Custom Item from Text";
  }
  return "Edit Item Text";
}

/** The label of the submit button. */
function submitLabel(creating: boolean): string {
  if (creating) {
    return "Create";
  }
  return "Save";
}

interface ItemTextDialogProps {
  /** The text of the display item, which the dialog edits. `undefined` creates a new item. */
  readonly raw: string | undefined;
  /** Shows the item text. Resolves to whether it did. */
  readonly onSubmit: (rawText: string) => Promise<boolean>;
  readonly onClose: () => void;
}

/**
 * The item text dialog of upstream `ItemsTab`: "Create Custom Item from Text" for a new item, or
 * "Edit Item Text" for the display item. A rarity drop-down gives the "Rarity:" line of text that
 * has none.
 */
function ItemTextDialog({ raw, onSubmit, onClose }: ItemTextDialogProps): JSX.Element {
  const [rarity, setRarity] = useState(rarityOf(raw ?? ""));
  const [text, setText] = useState(editedText(raw ?? ""));
  const [saving, setSaving] = useState(false);
  const creating = raw === undefined;

  async function submit(): Promise<void> {
    setSaving(true);
    const ok = await onSubmit(dialogItemText(text, rarity));
    setSaving(false);
    if (ok) {
      onClose();
    }
  }

  return (
    <Modal title={dialogTitle(creating)} onClose={onClose} closeButton={false}>
      <form
        className="item-text-dialog"
        onSubmit={(event) => {
          event.preventDefault();
          void submit();
        }}
      >
        <select
          aria-label="Rarity"
          value={rarity}
          disabled={saving}
          onChange={(event) => {
            const { value } = event.target;
            if (isRarity(value)) {
              setRarity(value);
            }
          }}
        >
          {RARITIES.map((entry) => (
            <option key={entry} value={entry}>
              {RARITY_LABELS[entry]}
            </option>
          ))}
        </select>
        <textarea
          aria-label="Item text"
          className="item-text-dialog-text"
          rows={TEXT_ROWS}
          value={text}
          disabled={saving}
          onChange={(event) => {
            setText(event.target.value);
          }}
        />
        <div className="modal-actions">
          <button type="submit" disabled={saving || text.trim() === ""}>
            {submitLabel(creating)}
          </button>
          <button type="button" onClick={onClose}>
            Cancel
          </button>
        </div>
      </form>
    </Modal>
  );
}

export { ItemTextDialog };
