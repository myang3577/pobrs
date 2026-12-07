// Inline handlers are idiomatic React; null slot mirrors IPC payloads.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import { CopyButton } from "../../../header/CopyButton";
import type { JSX } from "react";

interface PickerRowActionsProps {
  readonly itemName: string;
  readonly equipSlot: string | null;
  readonly rawText: string;
  readonly onDirectEquip?: ((slot: string, rawText: string) => Promise<boolean>) | undefined;
  readonly onAddToPool?: ((rawText: string) => Promise<boolean>) | undefined;
}

/** One-click `Equip`, `+ Pool`, and `Copy` action buttons for unique and base item picker rows. */
function PickerRowActions({
  itemName,
  equipSlot,
  rawText,
  onDirectEquip,
  onAddToPool,
}: PickerRowActionsProps): JSX.Element {
  return (
    <span className="picker-row-actions">
      {onDirectEquip !== undefined && equipSlot !== null && (
        <button
          type="button"
          className="picker-action"
          aria-label={`Equip ${itemName} to ${equipSlot}`}
          onClick={() => {
            void onDirectEquip(equipSlot, rawText);
          }}
        >
          Equip
        </button>
      )}
      {onAddToPool !== undefined && (
        <button
          type="button"
          className="picker-action"
          aria-label={`Add ${itemName} to item pool`}
          onClick={() => {
            void onAddToPool(rawText);
          }}
        >
          + Pool
        </button>
      )}
      <CopyButton label={`${itemName} item text`} text={rawText} />
    </span>
  );
}

export { PickerRowActions };
export type { PickerRowActionsProps };
