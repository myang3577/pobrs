// Null slots mirror IPC payloads.

import { deltaDirection, formatSignedDelta } from "../../skills/ranking/format-rank";
import type { JSX } from "react";
import { PickerRowActions } from "../card/PickerRowActions";
import { PreviewButton } from "../card/PreviewButton";
import type { UniqueItemOption } from "../../../backend/types";

interface UniquePickerRowProps {
  readonly row: UniqueItemOption;
  /** Change of the sort stat. */
  readonly change: number | undefined;
  readonly equipSlot: string | null;
  readonly onPick: () => void;
  readonly onPreview: () => void;
  readonly onDirectEquip?: ((slot: string, rawText: string) => Promise<boolean>) | undefined;
  readonly onAddToPool?: ((rawText: string) => Promise<boolean>) | undefined;
}

/** A row of the item database: preview button, change of the sort stat, and quick actions. */
function UniquePickerRow({
  row,
  change,
  equipSlot,
  onPick,
  onPreview,
  onDirectEquip,
  onAddToPool,
}: UniquePickerRowProps): JSX.Element {
  return (
    <li className="picker-row">
      <PreviewButton
        label={`${row.name} (${row.base_name}, ${row.item_type})`}
        copyText={row.raw}
        onPick={onPick}
        onPreview={onPreview}
      />
      {change !== undefined && (
        <span
          className={`rank-delta rank-delta-${deltaDirection(formatSignedDelta(change))}`}
          aria-label="Change of the sort stat"
        >
          {formatSignedDelta(change)}
        </span>
      )}
      <PickerRowActions
        itemName={row.name}
        equipSlot={equipSlot}
        rawText={row.raw}
        onDirectEquip={onDirectEquip}
        onAddToPool={onAddToPool}
      />
    </li>
  );
}

export { UniquePickerRow };
