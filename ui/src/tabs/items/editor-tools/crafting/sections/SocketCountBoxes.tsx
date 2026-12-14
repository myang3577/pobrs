// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import { MAX_SOCKETS, formatSocketCounts, socketCounts } from "./socket-layout";
import type { JSX } from "react";
import type { SocketSectionProps } from "./socket-section-props";

const NO_SOCKETS = 0;

/** A socket count from a number box, or `undefined` when it is not one. */
function countOf(value: string): number | undefined {
  const count = Number(value);
  if (!Number.isInteger(count) || count < NO_SOCKETS) {
    return undefined;
  }
  return Math.min(count, MAX_SOCKETS);
}

/** The `S` (rune sockets) and `J` (jewel sockets) boxes of upstream `PoE` 2 `ItemsTab`. */
function SocketCountBoxes({ craftState, disabled, onPatch }: SocketSectionProps): JSX.Element {
  const { jewels, runes } = socketCounts(craftState.sockets);
  const boxes = [
    {
      count: runes,
      label: "S",
      layout: (next: number): string => formatSocketCounts(next, jewels),
    },
    {
      count: jewels,
      label: "J",
      layout: (next: number): string => formatSocketCounts(runes, next),
    },
  ];
  return (
    <div className="craft-row" aria-label="Socket controls">
      {boxes.map((box) => (
        <label key={box.label} className="item-control-row">
          <span className="muted">{box.label}</span>
          <input
            type="number"
            aria-label={`${box.label} sockets`}
            min={NO_SOCKETS}
            max={MAX_SOCKETS}
            value={box.count}
            disabled={disabled}
            onChange={(event) => {
              const next = countOf(event.target.value);
              if (next !== undefined && next !== box.count) {
                void onPatch({ sockets: box.layout(next) });
              }
            }}
          />
        </label>
      ))}
    </div>
  );
}

export { SocketCountBoxes };
