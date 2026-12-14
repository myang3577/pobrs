// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Zero is the count of an empty list; null matches the IPC slot type.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, SharedItem } from "../../../../backend/types";
import { allowItemDrop, takeDraggedItem } from "../list/item-drag";
import { CardLayout } from "../../card/CardLayout";
import type { DraggedItem } from "../list/item-drag";
import { ItemConfirmModal } from "../list/ItemConfirmModal";
import type { JSX } from "react";
import { SharedItemRow } from "./SharedItemRow";
import type { SharedItems } from "./use-shared-items";
import { useState } from "react";
import { useTextComparisons } from "../../card/computed/use-item-comparisons";

const EMPTY_SHARED_TEXT =
  "This is a list of items that will be shared between all of your builds. " +
  "You can add items to this list by dragging them from one of the other lists.";

interface SharedItemListProps {
  readonly game: Game;
  readonly shared: SharedItems;
  /** Opens a double-clicked shared item in the display/editor panel. */
  readonly onOpen?: ((rawText: string, slot: string | null) => void) | undefined;
}

function acceptsShare(dropped: DraggedItem): boolean {
  return dropped.kind === "pool" || dropped.kind === "catalog";
}

function dispatchShareDrop(dropped: DraggedItem, shared: SharedItems): void {
  if (dropped.kind === "pool") {
    shared.handleShare(dropped.id);
    return;
  }
  if (dropped.kind === "catalog") {
    shared.handleShareRaw(dropped.raw);
  }
}

function clearHoveredMatching(current: SharedItem | undefined, id: number): SharedItem | undefined {
  if (current?.id === id) {
    return undefined;
  }
  return current;
}

function clearSelectedMatching(current: number | undefined, id: number): number | undefined {
  if (current === id) {
    return undefined;
  }
  return current;
}

/**
 * Upstream `SharedItemListControl`: "Shared items:" label, single top-right "Delete" button with
 * confirm popup, drag-to-share, drag-to-pool/slot, double-click to open, and hover preview.
 */
function SharedItemList({ game, shared, onOpen }: SharedItemListProps): JSX.Element {
  const [selectedId, setSelectedId] = useState<number>();
  const [hovered, setHovered] = useState<SharedItem>();
  const [confirmItem, setConfirmItem] = useState<SharedItem>();
  const selected = shared.items.find((item) => item.id === selectedId);
  const diffs = useTextComparisons(hovered?.raw, null);

  return (
    // Drop target accepts build items and catalog items dragged into the shared list.
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions
    <section
      aria-label="Shared items"
      className="item-pool"
      onDragOver={(event) => {
        allowItemDrop(event, acceptsShare);
      }}
      onDrop={(event) => {
        const dropped = takeDraggedItem(event, acceptsShare);
        if (dropped !== undefined) {
          dispatchShareDrop(dropped, shared);
        }
      }}
    >
      <header className="shared-items-header">
        <span>Shared items:</span>
        <button
          type="button"
          disabled={selected === undefined}
          onClick={() => {
            if (selected !== undefined) {
              setConfirmItem(selected);
            }
          }}
        >
          Delete
        </button>
      </header>
      {shared.error !== "" && (
        <p role="alert" className="banner error">
          {shared.error}
        </p>
      )}
      {shared.items.length === 0 && <p className="muted">{EMPTY_SHARED_TEXT}</p>}
      <CardLayout raw={hovered?.raw} diffs={diffs}>
        <ul className="item-pool-list" aria-label="Shared item list">
          {shared.items.map((item) => (
            <SharedItemRow
              key={item.id}
              game={game}
              item={item}
              selected={selected?.id === item.id}
              onSelect={setSelectedId}
              onOpen={onOpen}
              onHover={setHovered}
              onHoverEnd={(id) => {
                setHovered((current) => clearHoveredMatching(current, id));
              }}
              onRequestDelete={setConfirmItem}
            />
          ))}
        </ul>
      </CardLayout>
      {confirmItem !== undefined && (
        <ItemConfirmModal
          title="Delete Item"
          message={`Are you sure you want to remove '${confirmItem.title}' from the shared item list?`}
          onConfirm={() => {
            setSelectedId((current) => clearSelectedMatching(current, confirmItem.id));
            shared.handleRemove(confirmItem.id);
          }}
          onClose={() => {
            setConfirmItem(undefined);
          }}
        />
      )}
    </section>
  );
}

export { SharedItemList };
