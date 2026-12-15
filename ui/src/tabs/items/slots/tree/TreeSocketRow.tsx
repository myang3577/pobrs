// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Tauri `Option<u32>` arguments use JSON null for an empty jewel socket.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView, BuildView, TreeJewelSocketView } from "../../../../backend/types";
import type { ItemsTabProps, TreeSlotTools } from "../../layout/items-tab-props";
import { useRef, useState } from "react";
import type { JSX } from "react";
import type { SlotChoice } from "../SlotSelectRow";
import { SlotItemCard } from "../hover/SlotItemCard";
import { SlotSelectRow } from "../SlotSelectRow";
import { SocketTreePreview } from "../../../../tree/draw/scene/SocketTreePreview";
import { ViewportTooltip } from "../../../../shared/anchored-layer/ViewportTooltip";
import { useItemHover } from "../hover/use-item-hover";
import { useOpenKey } from "../use-open-key";

interface TreeSocketRowProps {
  readonly build: BuildView;
  /** 1-based place of the socket among the allocated sockets. */
  readonly index: number;
  readonly socket: TreeJewelSocketView;
  /** Items in the jewel sockets of the passive tree. */
  readonly socketed: ReadonlySet<number>;
  readonly treeTools: TreeSlotTools;
  readonly onSetJewel: ItemsTabProps["edits"]["handleSetTreeJewel"];
  /** Shows a copy of the jewel of the socket as the display item (the E key over the row). */
  readonly onOpenItem: (itemId: number) => void;
}

/** The jewels of the build; jewels in other sockets or gear get "(equipped)". */
function socketChoices(
  build: BuildView,
  socket: TreeJewelSocketView,
  socketed: ReadonlySet<number>,
): readonly SlotChoice[] {
  const worn = new Set(build.items.map((item) => item.id));
  const choices = build.jewel_items.map(({ id, title }) => {
    if (id !== socket.item_id && (socketed.has(id) || worn.has(id))) {
      return { id, title: `${title} (equipped)` };
    }
    return { id, title };
  });
  if (socket.item_id === null || choices.some(({ id }) => id === socket.item_id)) {
    return choices;
  }
  return [...choices, { id: socket.item_id, title: socket.item_title ?? `Item ${socket.item_id}` }];
}

function socketedJewel(build: BuildView, socket: TreeJewelSocketView): BuildItemView | undefined {
  return build.all_items.find((item) => item.id === socket.item_id);
}

function itemIdOf(value: string): number | null {
  if (value === "") {
    return null;
  }
  return Number(value);
}

/**
 * The "Socket #N:" row of a jewel socket of the passive tree, with a view of the tree around the
 * socket and the card of its jewel on hover (upstream `ItemSlotControl` with a node ID).
 */
function TreeSocketRow({
  build,
  index,
  socket,
  socketed,
  treeTools,
  onSetJewel,
  onOpenItem,
}: TreeSocketRowProps): JSX.Element {
  const jewel = socketedJewel(build, socket);
  const { hovered, hover } = useItemHover(jewel?.raw);
  const [focused, setFocused] = useState(false);
  const rowRef = useRef<HTMLDivElement>(null);
  useOpenKey(hovered, socket.item_id ?? undefined, onOpenItem);
  const label = `Socket #${index}`;
  const preview = (hovered || focused) && treeTools.tree !== undefined;
  const card = hovered && jewel !== undefined;
  return (
    <div
      ref={rowRef}
      className="slot-row"
      onMouseEnter={() => {
        hover(true);
      }}
      onMouseLeave={() => {
        hover(false);
      }}
      onBlur={() => {
        setFocused(false);
      }}
    >
      <SlotSelectRow
        label={label}
        name={`${label}: ${socket.node_name}`}
        itemId={socket.item_id ?? undefined}
        items={socketChoices(build, socket, socketed)}
        onFocus={() => {
          setFocused(true);
        }}
        onChange={(value) => {
          void onSetJewel(socket.node_id, itemIdOf(value));
        }}
      />
      {(preview || card) && (
        <ViewportTooltip anchorRef={rowRef} className="slot-tooltip" role="tooltip">
          {preview && (
            <SocketTreePreview build={build} socket={socket.node_id} workbench={treeTools} />
          )}
          {card && <SlotItemCard item={jewel} />}
        </ViewportTooltip>
      )}
    </div>
  );
}

export { TreeSocketRow };
