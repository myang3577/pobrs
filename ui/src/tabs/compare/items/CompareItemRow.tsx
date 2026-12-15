// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// The slot label is a small local component of the row.
/* oxlint-disable react/no-multi-comp */

import type { ItemRow, ItemSide } from "./item-rows";
import { SLOT_DIFF_TEXT, slotDiff } from "./slot-diff";
import type { CopyActions } from "./CopyButtons";
import { CopyButtons } from "./CopyButtons";
import { ItemName } from "./ItemName";
import type { JSX } from "react";

interface CompareItemRowProps {
  readonly row: ItemRow;
  readonly copy: CopyActions;
  /** Shows the tree around a jewel socket of the active build. */
  readonly socket: SocketHover;
  /**
   * Shows the card of an item next to `anchor`. `primary` tells whether it is an item of the
   * active build.
   */
  readonly onPreview: (side: ItemSide, primary: boolean, anchor: HTMLElement) => void;
  readonly onHide: () => void;
}

/** Hover of the label of a jewel socket row. */
interface SocketHover {
  readonly handleHover: (socket: number, anchor: HTMLElement) => void;
  readonly handleHoverEnd: () => void;
}

/**
 * The label of a slot. Hover or focus on the label of a jewel socket shows the tree around it, as
 * upstream `DrawItems` draws `itemSlotHelper.DrawViewer`.
 */
function SlotLabel({
  row,
  socket,
}: {
  readonly row: ItemRow;
  readonly socket: SocketHover;
}): JSX.Element {
  const { place } = row;
  if (!("socket" in place)) {
    return <span>{row.label}:</span>;
  }
  function show(event: { readonly currentTarget: HTMLElement }): void {
    if ("socket" in place) {
      socket.handleHover(place.socket, event.currentTarget);
    }
  }
  return (
    <button
      type="button"
      className="hover-label"
      onBlur={socket.handleHoverEnd}
      onFocus={show}
      onMouseEnter={show}
      onMouseLeave={socket.handleHoverEnd}
    >
      {row.label}:
    </button>
  );
}

/** One row of the compact mode: the slot, both items, the mark between them, and the copies. */
function CompareItemRow(props: CompareItemRowProps): JSX.Element {
  const { row, copy, onPreview, onHide } = props;
  const diff = slotDiff(row.primary, row.compared);
  return (
    <tr>
      <th scope="row">
        <SlotLabel row={row} socket={props.socket} />
      </th>
      <td>
        <ItemName
          side={row.primary}
          onPreview={(side, anchor) => {
            onPreview(side, true, anchor);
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
          onPreview={(side, anchor) => {
            onPreview(side, false, anchor);
          }}
          onHide={onHide}
        />
      </td>
      <td>
        <CopyButtons row={row} actions={copy} />
      </td>
    </tr>
  );
}

export { CompareItemRow };
export type { SocketHover };
