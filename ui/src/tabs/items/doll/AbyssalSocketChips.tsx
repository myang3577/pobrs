// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ItemView } from "../../../backend/types";
import type { JSX } from "react";
import { parseAbyssalSocketSlot } from "./abyssal-sockets";

interface AbyssalSocketChipsProps {
  readonly parent: string;
  /** Abyssal socket slot names of `parent`, in socket order. */
  readonly sockets: readonly string[];
  readonly bySlot: ReadonlyMap<string, ItemView>;
  readonly selected: ItemView | undefined;
  readonly onSelect: (slot: string) => void;
  readonly onPreview: (item: ItemView) => void;
  readonly onPreviewEnd: () => void;
}

function chipClassName(filled: boolean): string {
  if (filled) {
    return "doll-abyssal-socket doll-abyssal-socket-filled";
  }
  return "doll-abyssal-socket doll-abyssal-socket-empty";
}

/**
 * Abyssal socket sub-slots of a gear slot. A filled socket shows its jewel card on hover, and a
 * click selects the socket slot.
 */
function AbyssalSocketChips({
  parent,
  sockets,
  bySlot,
  selected,
  onSelect,
  onPreview,
  onPreviewEnd,
}: AbyssalSocketChipsProps): JSX.Element {
  return (
    <div className="doll-abyssal-sockets" role="group" aria-label={`${parent} abyssal sockets`}>
      {sockets.map((slot) => {
        const item = bySlot.get(slot);
        const index = parseAbyssalSocketSlot(slot)?.index;
        function preview(): void {
          if (item !== undefined) {
            onPreview(item);
          }
        }
        return (
          <button
            key={slot}
            type="button"
            className={chipClassName(item !== undefined)}
            aria-label={`${slot}: ${item?.title ?? "empty"}`}
            aria-pressed={item !== undefined && item === selected}
            onClick={() => {
              onSelect(slot);
            }}
            onMouseEnter={preview}
            onMouseLeave={onPreviewEnd}
            onFocus={preview}
            onBlur={onPreviewEnd}
          >
            {index}
          </button>
        );
      })}
    </div>
  );
}

export { AbyssalSocketChips };
