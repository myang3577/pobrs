// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.

import type { ItemRow, ItemSide } from "./item-rows";
import type { BuildView } from "../../../backend/types";
import { CompareItemBlock } from "./expanded/CompareItemBlock";
import { CompareItemRow } from "./CompareItemRow";
import type { CopyActions } from "./CopyButtons";
import type { JSX } from "react";
import type { SocketHover } from "./CompareItemRow";

interface ItemRowListProps {
  readonly rows: readonly ItemRow[];
  readonly label: string;
  readonly expanded: boolean;
  readonly primary: BuildView;
  readonly compared: BuildView;
  readonly copy: CopyActions;
  readonly socket: SocketHover;
  readonly onPreview: (side: ItemSide, primary: boolean, anchor: HTMLElement) => void;
  readonly onHide: () => void;
}

/** The rows of a part of the Items view, compact in a table or expanded in full. */
function ItemRowList(props: ItemRowListProps): JSX.Element {
  const { rows, label, expanded, copy, onPreview, onHide } = props;
  if (expanded) {
    return (
      <div className="compare-item-blocks" aria-label={label}>
        {rows.map((row) => (
          <CompareItemBlock
            key={row.key}
            row={row}
            primary={props.primary}
            compared={props.compared}
            copy={copy}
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
            copy={copy}
            socket={props.socket}
            onPreview={onPreview}
            onHide={onHide}
          />
        ))}
      </tbody>
    </table>
  );
}

export { ItemRowList };
