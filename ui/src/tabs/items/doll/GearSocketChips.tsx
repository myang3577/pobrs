// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, ItemView } from "../../../backend/types";
import { gearSocketsLabel, parseGearSocketSlot } from "./gear-sockets";
import type { JSX } from "react";

interface GearSocketChipsProps {
  readonly game: Game;
  readonly parent: string;
  /** Socket slot names of `parent`, in socket order. */
  readonly sockets: readonly string[];
  readonly bySlot: ReadonlyMap<string, ItemView>;
  readonly selected: ItemView | undefined;
  readonly onSelect: (slot: string) => void;
  readonly onPreview: (item: ItemView) => void;
  readonly onPreviewEnd: () => void;
}

function chipClassName(filled: boolean): string {
  if (filled) {
    return "doll-gear-socket doll-gear-socket-filled";
  }
  return "doll-gear-socket doll-gear-socket-empty";
}

/**
 * Jewel socket sub-slots of a gear slot. A filled socket shows its jewel card on hover, and a
 * click selects the socket slot.
 */
function GearSocketChips({
  game,
  parent,
  sockets,
  bySlot,
  selected,
  onSelect,
  onPreview,
  onPreviewEnd,
}: GearSocketChipsProps): JSX.Element {
  return (
    <div className="doll-gear-sockets" role="group" aria-label={gearSocketsLabel(parent, game)}>
      {sockets.map((slot) => {
        const item = bySlot.get(slot);
        const index = parseGearSocketSlot(slot)?.index;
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

export { GearSocketChips };
