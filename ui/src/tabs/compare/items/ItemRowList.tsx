// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.

import type { ItemRow, ItemSide } from "./item-rows";
import type { BuildView } from "../../../backend/types";
import { CompareItemBlock } from "./CompareItemBlock";
import { CompareItemRow } from "./CompareItemRow";
import type { JSX } from "react";

interface ItemRowListProps {
  readonly rows: readonly ItemRow[];
  readonly label: string;
  readonly expanded: boolean;
  readonly primary: BuildView;
  readonly compared: BuildView;
  readonly onCopy: (row: ItemRow, equip: boolean) => void;
  readonly onPreview: (side: ItemSide, primary: boolean) => void;
  readonly onHide: () => void;
}

/** The rows of a part of the Items view, compact in a table or expanded in full. */
function ItemRowList(props: ItemRowListProps): JSX.Element {
  const { rows, label, expanded, onCopy, onPreview, onHide } = props;
  if (expanded) {
    return (
      <div className="compare-item-blocks" aria-label={label}>
        {rows.map((row) => (
          <CompareItemBlock
            key={row.key}
            row={row}
            primary={props.primary}
            compared={props.compared}
            onCopy={onCopy}
          />
        ))}
      </div>
    );
  }
  return (
    <table className="compare-table compare-items-table" aria-label={label}>
      <tbody>
        {rows.map((row) => (
          <CompareItemRow
            key={row.key}
            row={row}
            onCopy={onCopy}
            onPreview={onPreview}
            onHide={onHide}
          />
        ))}
      </tbody>
    </table>
  );
}

export { ItemRowList };
