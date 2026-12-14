// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Null matches the IPC slot type for unslotted item preview.
/* oxlint-disable unicorn/no-null */

// Props and DOM events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, SharedItem } from "../../../../backend/types";
import {
  clearHoveredItemText,
  setHoveredItemText,
  useHoveredItemCleanup,
} from "../../card/clipboard/item-clipboard";
import { endItemDrag, startItemDrag } from "../list/item-drag";
import { isDeleteKey, selectableRowClassName } from "../list/row-helpers";
import type { JSX } from "react";
import { itemRarity } from "../../card/item-display";

interface SharedItemRowProps {
  readonly game: Game;
  readonly item: SharedItem;
  readonly selected: boolean;
  readonly onSelect: (id: number) => void;
  readonly onOpen?: ((rawText: string, slot: string | null) => void) | undefined;
  readonly onHover: (item: SharedItem) => void;
  readonly onHoverEnd: (id: number) => void;
  readonly onRequestDelete: (item: SharedItem) => void;
}

/**
 * One row in upstream `SharedItemListControl`: drag-to-pool/slot, double-click open, hover card.
 */
function SharedItemRow({
  game,
  item,
  selected,
  onSelect,
  onOpen,
  onHover,
  onHoverEnd,
  onRequestDelete,
}: SharedItemRowProps): JSX.Element {
  const rarityClass = `item-card-${itemRarity(item.raw).toLowerCase()}`;
  useHoveredItemCleanup(item.raw);

  function handlePreview(): void {
    setHoveredItemText(item.raw);
    onHover(item);
  }

  function handlePreviewEnd(): void {
    clearHoveredItemText(item.raw);
    onHoverEnd(item.id);
  }

  return (
    // Drag on the row transfers the shared item to the build or an equipment slot.
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions
    <li
      className={selectableRowClassName(selected)}
      draggable
      onDragStart={(event) => {
        startItemDrag(event, { game, id: item.id, kind: "shared", raw: item.raw });
      }}
      onDragEnd={endItemDrag}
    >
      <button
        type="button"
        className={`item-list-entry ${rarityClass}`}
        aria-pressed={selected}
        onClick={() => {
          onSelect(item.id);
        }}
        onDoubleClick={() => {
          onOpen?.(item.raw, null);
        }}
        onKeyDown={(event) => {
          if (isDeleteKey(event)) {
            event.preventDefault();
            onRequestDelete(item);
          }
        }}
        onFocus={handlePreview}
        onBlur={handlePreviewEnd}
        onMouseEnter={handlePreview}
        onMouseLeave={handlePreviewEnd}
      >
        <span className="item-list-name">{item.title}</span>
      </button>
    </li>
  );
}

export { SharedItemRow };
