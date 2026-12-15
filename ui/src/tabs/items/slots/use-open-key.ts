// DOM events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The E key of upstream `ItemsTab`: it opens the item of the slot under the mouse.

import { isModalOpen, isTextEditing } from "../../../state/use-history-shortcuts";
import { useEffect, useEffectEvent } from "react";

function isOpenKey(event: KeyboardEvent): boolean {
  return (
    event.key.toLowerCase() === "e" &&
    !event.ctrlKey &&
    !event.metaKey &&
    !event.altKey &&
    !event.shiftKey
  );
}

/** Opens item `itemId`, if any, with the E key while `hovered` (the mouse is over its slot). */
function useOpenKey(
  hovered: boolean,
  itemId: number | undefined,
  onOpen: (itemId: number) => void,
): void {
  const handleKeyDown = useEffectEvent((event: KeyboardEvent): void => {
    if (!hovered || itemId === undefined || !isOpenKey(event)) {
      return;
    }
    if (isTextEditing(event.target) || isModalOpen()) {
      return;
    }
    event.preventDefault();
    onOpen(itemId);
  });
  const listening = hovered && itemId !== undefined;
  useEffect(() => {
    if (!listening) {
      return (): void => {
        // No listener while the mouse is not over a slot with an item.
      };
    }
    document.addEventListener("keydown", handleKeyDown);
    return (): void => {
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [listening]);
}

export { useOpenKey };
