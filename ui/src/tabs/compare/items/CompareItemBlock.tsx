import { SLOT_DIFF_TEXT, slotDiff } from "./slot-diff";
import type { BuildView } from "../../../backend/types";
import type { CopyActions } from "./CopyButtons";
import { CopyButtons } from "./CopyButtons";
import { ExpandedItem } from "./ExpandedItem";
import type { ItemDetails } from "./item-details";
import type { ItemRow } from "./item-rows";
import type { JSX } from "react";
import { itemDetails } from "./item-details";
import { modMap } from "./mod-diff";

interface CompareItemBlockProps {
  readonly row: ItemRow;
  readonly primary: BuildView;
  readonly compared: BuildView;
  readonly copy: CopyActions;
}

function detailsOf(build: BuildView, side: ItemRow["primary"]): ItemDetails | undefined {
  if (side === undefined) {
    return undefined;
  }
  return itemDetails(build, side);
}

/** One slot of the expanded mode: both items in full, with marks on the lines that differ. */
function CompareItemBlock({ row, primary, compared, copy }: CompareItemBlockProps): JSX.Element {
  const diff = slotDiff(row.primary, row.compared);
  const own = detailsOf(primary, row.primary);
  const other = detailsOf(compared, row.compared);
  return (
    <section className="compare-item-block" aria-label={row.label}>
      <h4>
        {row.label}:{" "}
        <span className="compare-slot-diff" data-diff={diff}>
          {SLOT_DIFF_TEXT[diff]}
        </span>{" "}
        <CopyButtons row={row} actions={copy} />
      </h4>
      <div className="compare-columns">
        <ExpandedItem side={row.primary} details={own} other={modMap(other?.mods ?? [])} />
        <ExpandedItem side={row.compared} details={other} other={modMap(own?.mods ?? [])} />
      </div>
    </section>
  );
}

export { CompareItemBlock };
