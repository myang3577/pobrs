import {
  clearHoveredItemText,
  setHoveredItemText,
  useHoveredItemCleanup,
} from "../../card/clipboard/item-clipboard";
import { useState } from "react";

interface ItemHover {
  readonly hovered: boolean;
  readonly hover: (entered: boolean) => void;
}

/** The text of the hovered item, which the copy shortcut copies. */
function hoveredText(hovered: boolean, raw: string | undefined): string | undefined {
  if (hovered) {
    return raw;
  }
  return undefined;
}

/** Whether the pointer is on a slot row. The item text `raw` of the row is the copy target then. */
function useItemHover(raw: string | undefined): ItemHover {
  const [hovered, setHovered] = useState(false);
  useHoveredItemCleanup(hoveredText(hovered, raw));
  function hover(entered: boolean): void {
    setHovered(entered);
    if (raw === undefined) {
      return;
    }
    if (entered) {
      setHoveredItemText(raw);
    } else {
      clearHoveredItemText(raw);
    }
  }
  return { hover, hovered };
}

export { useItemHover };
