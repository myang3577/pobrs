// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { BaseItemPicker } from "./base-picker/BaseItemPicker";
import type { FormView } from "./editor-tools/use-custom-form-view";
import { ItemDiffBadges } from "./pool/ItemDiffBadges";
import type { JSX } from "react";
import { SlotSelect } from "./SlotSelect";

/** Feedback of the clipboard shortcuts and of the last picked item. */
function renderFormStatus(
  clipboardStatus: string | undefined,
  notice: string | undefined,
): JSX.Element {
  return (
    <>
      {clipboardStatus !== undefined && (
        <p className="muted item-clipboard-status" role="status" aria-label="Item clipboard status">
          {clipboardStatus}
        </p>
      )}
      {notice !== undefined && (
        <p className="muted" role="status">
          {notice}
        </p>
      )}
    </>
  );
}

/**
 * Panel for pasting raw Path of Exile item text and equipping it into a chosen slot. Pasting item
 * text anywhere on the Items tab outside a text field fills it in.
 */
function EquipCustomItemForm({
  canEdit,
  view,
}: {
  readonly canEdit: boolean;
  readonly view: FormView;
}): JSX.Element {
  return (
    <form
      className="equip-custom-form"
      onSubmit={(event) => {
        void view.form.handleSubmit(event);
      }}
    >
      <h2>Paste / Equip Custom Item</h2>
      <div className="form-row">
        <SlotSelect
          slots={view.form.slots}
          value={view.form.effectiveSlot}
          disabled={!canEdit}
          onChange={view.form.handleSlotChange}
        />
        <button type="submit" disabled={!canEdit || view.form.rawText.trim() === ""}>
          Equip
        </button>
      </div>
      {renderFormStatus(view.form.clipboardStatus, view.form.notice)}
      <button
        type="button"
        aria-expanded={view.creating}
        disabled={!canEdit}
        onClick={view.handleToggleCreating}
      >
        Create from Base
      </button>
      {view.creating && (
        <BaseItemPicker
          bases={view.bases}
          slots={view.form.slots}
          onPick={view.form.handlePick}
          onDirectEquip={view.handleDirectEquip}
          onAddToPool={view.handleAddToPool}
        />
      )}
      <label>
        Paste item text
        <textarea
          aria-label="Custom item text"
          rows={5}
          value={view.form.rawText}
          disabled={!canEdit}
          placeholder="Paste Path of Exile item text..."
          onChange={(event) => {
            view.form.setRawText(event.target.value);
          }}
        />
      </label>
      <ItemDiffBadges diffs={view.formDiffs} />
    </form>
  );
}

export { EquipCustomItemForm };
