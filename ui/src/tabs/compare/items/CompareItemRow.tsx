// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { ItemRow, ItemSide } from "./item-rows";
import { SLOT_DIFF_TEXT, slotDiff } from "./slot-diff";
import { CopyButtons } from "./CopyButtons";
import { ItemName } from "./ItemName";
import type { JSX } from "react";

interface CompareItemRowProps {
  readonly row: ItemRow;
  readonly onCopy: (row: ItemRow, equip: boolean) => void;
  /** Shows the card of an item. `primary` tells whether it is an item of the active build. */
  readonly onPreview: (side: ItemSide, primary: boolean) => void;
  readonly onHide: () => void;
}

/** One row of the compact mode: the slot, both items, the mark between them, and the copies. */
function CompareItemRow({ row, onCopy, onPreview, onHide }: CompareItemRowProps): JSX.Element {
  const diff = slotDiff(row.primary, row.compared);
  return (
    <tr>
      <th scope="row">{row.label}:</th>
      <td>
        <ItemName
          side={row.primary}
          onPreview={(side) => {
            onPreview(side, true);
          }}
          onHide={onHide}
        />
      </td>
      <td className="compare-slot-diff" data-diff={diff}>
        {SLOT_DIFF_TEXT[diff]}
      </td>
      <td>
        <ItemName
          side={row.compared}
          onPreview={(side) => {
            onPreview(side, false);
          }}
          onHide={onHide}
        />
      </td>
      <td>
        <CopyButtons row={row} onCopy={onCopy} />
      </td>
    </tr>
  );
}

export { CompareItemRow };
