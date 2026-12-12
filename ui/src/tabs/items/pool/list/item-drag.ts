// A pool item that the user drags (upstream `ItemListControl` drags), and the targets that take
// It: another row of the list moves it, and an equipment slot equips it.

// Drag events are mutable DOM types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { DragEvent } from "react";

/** The item of the current drag. Browsers hide drag data until the drop, so it is kept here. */
interface DraggedItem {
  readonly id: number;
  /** The equipment slots that the item fits. */
  readonly slots: readonly string[];
}

const ITEM_DRAG_TYPE = "application/x-pobrs-item";

const current: { item: DraggedItem | undefined } = { item: undefined };

/** Starts a drag of `item`. */
function startItemDrag(event: DragEvent, item: DraggedItem): void {
  current.item = item;
  event.dataTransfer.effectAllowed = "move";
  // Some browsers start a drag only when it has data.
  event.dataTransfer.setData(ITEM_DRAG_TYPE, String(item.id));
}

function endItemDrag(): void {
  current.item = undefined;
}

/**
 * Lets a target take the dragged item when `accepts` allows it. Returns the item, which the
 * `drop` handler then gets from `takeDraggedItem`.
 */
function allowItemDrop(event: DragEvent, accepts: (item: DraggedItem) => boolean): void {
  if (current.item !== undefined && accepts(current.item)) {
    event.preventDefault();
    event.dataTransfer.dropEffect = "move";
  }
}

/** The dropped item, when `accepts` allows it. Ends the drag. */
function takeDraggedItem(
  event: DragEvent,
  accepts: (item: DraggedItem) => boolean,
): DraggedItem | undefined {
  const { item } = current;
  if (item === undefined || !accepts(item)) {
    return undefined;
  }
  event.preventDefault();
  current.item = undefined;
  return item;
}

export { allowItemDrop, endItemDrag, startItemDrag, takeDraggedItem };
export type { DraggedItem };
