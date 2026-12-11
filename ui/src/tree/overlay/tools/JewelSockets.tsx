// The view has `null` for an empty socket.
/* oxlint-disable unicorn/no-null */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JewelItemView, TreeJewelSocketView } from "../../../backend/types";
import type { JSX } from "react";
import { SlotIcon } from "../../../assets/ui-art/SlotIcon";

const EMPTY_VALUE = "";

interface JewelChoice {
  readonly id: number;
  readonly title: string;
}

interface JewelSocketsProps {
  readonly sockets: readonly TreeJewelSocketView[];
  readonly items: readonly JewelItemView[];
  readonly onSetJewel: (nodeId: number, itemId: number | null) => void;
}

/** The jewel items for one socket. The jewel in the socket stays listed even if it is not one. */
function choicesFor(
  socket: TreeJewelSocketView,
  items: readonly JewelItemView[],
): readonly JewelChoice[] {
  const { item_id: socketed, item_title: title } = socket;
  if (socketed === null || items.some((item) => item.id === socketed)) {
    return items;
  }
  return [...items, { id: socketed, title: title ?? `Item ${socketed}` }];
}

function selectValue(socket: TreeJewelSocketView): string {
  if (socket.item_id === null) {
    return EMPTY_VALUE;
  }
  return String(socket.item_id);
}

/** The item ID of a select value. `null` for (Empty). */
function itemIdOf(value: string): number | null {
  if (value === EMPTY_VALUE) {
    return null;
  }
  return Number(value);
}

/** One select per allocated jewel socket, or a hint when the tree has none allocated. */
function socketList({ sockets, items, onSetJewel }: JewelSocketsProps): JSX.Element {
  if (sockets.length === 0) {
    return <p className="muted">Allocate a jewel socket on the tree to socket a jewel.</p>;
  }
  return (
    <section aria-label="Jewel Sockets" className="jewel-sockets">
      <h2>Jewel Sockets</h2>
      {sockets.map((socket) => (
        <label key={socket.node_id} className="jewel-socket">
          <span className="item-select-header">
            <SlotIcon slot="Jewel" />
            <span>
              {socket.node_name} <small className="muted">#{socket.node_id}</small>
            </span>
          </span>
          <select
            aria-label={`Jewel in ${socket.node_name} #${socket.node_id}`}
            value={selectValue(socket)}
            onChange={(event) => {
              onSetJewel(socket.node_id, itemIdOf(event.target.value));
            }}
          >
            <option value={EMPTY_VALUE}>(Empty)</option>
            {choicesFor(socket, items).map((item) => (
              <option key={item.id} value={String(item.id)}>
                {item.title}
              </option>
            ))}
          </select>
        </label>
      ))}
    </section>
  );
}

/** The jewel socket selects of the active tree spec, in a menu of the tree bar. */
function JewelSockets(props: JewelSocketsProps): JSX.Element {
  return (
    <details className="tree-jewels">
      <summary>Jewels ({props.sockets.length})</summary>
      <div className="tree-jewels-panel">{socketList(props)}</div>
    </details>
  );
}

export { JewelSockets };
