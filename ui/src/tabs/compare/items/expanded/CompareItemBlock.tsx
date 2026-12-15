import { SLOT_DIFF_TEXT, slotDiff } from "../slot-diff";
import type { BuildView } from "../../../../backend/types";
import type { CopyActions } from "../CopyButtons";
import { CopyButtons } from "../CopyButtons";
import { ExpandedItem } from "./ExpandedItem";
import type { ItemDetails } from "./item-details";
import type { ItemRow } from "../item-rows";
import type { JSX } from "react";
import { MISSING_NODE_TEXT } from "../ItemName";
import { itemDetails } from "./item-details";
import { modMap } from "./mod-diff";

interface CompareItemBlockProps {
  readonly row: ItemRow;
  readonly primary: BuildView;
  readonly compared: BuildView;
  readonly copy: CopyActions;
}

const NO_MODS: readonly string[] = [];

function detailsOf(build: BuildView, side: ItemRow["primary"]): ItemDetails | undefined {
  if (side === undefined) {
    return undefined;
  }
  return itemDetails(build, side);
}

function modsOf(details: ItemDetails | undefined): ReadonlyMap<string, string> {
  return modMap(details?.modSections.flat() ?? NO_MODS);
}

/**
 * One slot of the expanded mode: the slot and its mark, then both items in full with marks on the
 * lines that differ. "Copy" and "Equip" sit over the compared item, as upstream draws them.
 */
function CompareItemBlock({ row, primary, compared, copy }: CompareItemBlockProps): JSX.Element {
  const diff = slotDiff(row.primary, row.compared);
  const own = detailsOf(primary, row.primary);
  const other = detailsOf(compared, row.compared);
  return (
    <section className="compare-item-block" aria-label={row.label}>
      <h4>
        {row.label}:
        {row.primary?.unallocated === true && (
          <span className="compare-item-warning">{MISSING_NODE_TEXT}</span>
        )}{" "}
        <span className="compare-slot-diff" data-diff={diff}>
          {SLOT_DIFF_TEXT[diff]}
        </span>
      </h4>
      <div className="compare-columns">
        <ExpandedItem side={row.primary} details={own} other={modsOf(other)} />
        <ExpandedItem side={row.compared} details={other} other={modsOf(own)}>
          <CopyButtons row={row} actions={copy} />
        </ExpandedItem>
      </div>
    </section>
  );
}

export { CompareItemBlock };
