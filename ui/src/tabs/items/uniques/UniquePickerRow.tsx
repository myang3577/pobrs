// Null slots mirror IPC payloads.

import {
  deltaDirection,
  formatRelativeDelta,
  formatSignedDelta,
} from "../../skills/ranking/format-rank";
import type { JSX } from "react";
import { PickerRowActions } from "../card/PickerRowActions";
import { PreviewButton } from "../card/PreviewButton";

interface UniqueRowData {
  readonly name: string;
  readonly base_lines: readonly string[];
  readonly base_name: string;
  readonly item_type: string;
  readonly default_slot: string | null;
  readonly raw: string;
  readonly delta?: number | undefined;
  readonly relative_delta?: number | undefined;
}

interface UniquePickerRowProps {
  readonly row: UniqueRowData;
  readonly equipSlot: string | null;
  readonly onPick: () => void;
  readonly onPreview: () => void;
  readonly onDirectEquip?: ((slot: string, rawText: string) => Promise<boolean>) | undefined;
  readonly onAddToPool?: ((rawText: string) => Promise<boolean>) | undefined;
}

function formatImpact(row: UniqueRowData):
  | {
      readonly direction: "negative" | "neutral" | "positive";
      readonly text: string;
    }
  | undefined {
  if (row.delta === undefined || row.relative_delta === undefined) {
    return undefined;
  }
  const signed = formatSignedDelta(row.delta);
  const rel = formatRelativeDelta(row.relative_delta);
  return { direction: deltaDirection(signed), text: `${rel} (${signed})` };
}

/** One unique browser list row with preview button, optional impact delta, and quick actions. */
function UniquePickerRow({
  row,
  equipSlot,
  onPick,
  onPreview,
  onDirectEquip,
  onAddToPool,
}: UniquePickerRowProps): JSX.Element {
  const impact = formatImpact(row);
  return (
    <li className="picker-row">
      <PreviewButton
        label={`${row.name} (${row.base_name}, ${row.item_type})`}
        copyText={row.raw}
        onPick={onPick}
        onPreview={onPreview}
      />
      {impact !== undefined && (
        <span
          className={`rank-delta rank-delta-${impact.direction}`}
          aria-label="Unique impact delta"
        >
          {impact.text}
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
export type { UniqueRowData };
