// Dragged items across the Items tab (pool, item databases, and shared items).

// Drag events are mutable DOM types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { DragEvent } from "react";
import type { Game } from "../../../../backend/types";

type DraggedItem =
  | {
      readonly kind: "pool";
      readonly id: number;
      readonly raw: string;
      readonly slots: readonly string[];
    }
  | {
      readonly kind: "catalog";
      readonly game: Game;
      readonly raw: string;
      readonly baseName: string;
      readonly itemType: string;
      readonly defaultSlot: string | null;
    }
  | {
      readonly kind: "shared";
      readonly game: Game;
      readonly id: number;
      readonly raw: string;
    };

const ITEM_DRAG_TYPE = "application/x-pobrs-item";

const current: { item: DraggedItem | undefined } = { item: undefined };

function dragPayload(item: DraggedItem): string {
  if (item.kind === "catalog") {
    return item.raw;
  }
  return String(item.id);
}

function dropEffectFor(item: DraggedItem): "copy" | "move" {
  if (item.kind === "pool") {
    return "move";
  }
  return "copy";
}

/** Starts a drag of `item`. */
function startItemDrag(event: DragEvent, item: DraggedItem): void {
  current.item = item;
  event.dataTransfer.effectAllowed = "copyMove";
  // Some browsers start a drag only when it has data.
  event.dataTransfer.setData(ITEM_DRAG_TYPE, dragPayload(item));
}

function endItemDrag(): void {
  current.item = undefined;
}

/** Lets a target take the dragged item when `accepts` allows it. */
function allowItemDrop(event: DragEvent, accepts: (item: DraggedItem) => boolean): void {
  if (current.item !== undefined && accepts(current.item)) {
    event.preventDefault();
    event.dataTransfer.dropEffect = dropEffectFor(current.item);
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
