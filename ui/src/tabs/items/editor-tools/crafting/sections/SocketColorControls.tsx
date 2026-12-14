// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Inline handlers are idiomatic React; socket numbers read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

import {
  SOCKET_COLORS,
  canAddSocket,
  formatSockets,
  isColored,
  parseSockets,
  withColor,
  withLink,
  withNewSocket,
} from "./socket-layout";
import type { JSX } from "react";
import type { Socket } from "./socket-layout";
import type { SocketSectionProps } from "./socket-section-props";

/** The positions of the sockets that have a colour drop-down. */
function coloredIndexes(sockets: readonly Socket[]): readonly number[] {
  const indexes: number[] = [];
  for (const [index, socket] of sockets.entries()) {
    if (isColored(socket)) {
      indexes.push(index);
    }
  }
  return indexes;
}

/** Whether the socket after `index` is linked to it. */
function linkedToNext(sockets: readonly Socket[], index: number): boolean {
  return sockets[index + 1]?.group === sockets[index]?.group;
}

/**
 * The socket colour drop-downs of upstream `PoE` 1 `ItemsTab`, with a link check box between two
 * sockets and a "+" button that adds a socket.
 */
function SocketColorControls({ craftState, disabled, onPatch }: SocketSectionProps): JSX.Element {
  const sockets = parseSockets(craftState.sockets);
  function patch(next: readonly Socket[]): void {
    void onPatch({ sockets: formatSockets(next) });
  }
  function control(index: number): JSX.Element {
    const socket = sockets[index];
    const next = sockets[index + 1];
    return (
      // Sockets have no identity apart from their position.
      <span key={index} className="socket-control">
        <select
          aria-label={`Socket ${index + 1} colour`}
          value={socket?.color}
          disabled={disabled}
          onChange={(event) => {
            patch(withColor(sockets, index, event.target.value));
          }}
        >
          {SOCKET_COLORS.map((color) => (
            <option key={color} value={color}>
              {color}
            </option>
          ))}
        </select>
        {next !== undefined && isColored(next) && (
          <input
            type="checkbox"
            aria-label={`Link sockets ${index + 1} and ${index + 2}`}
            checked={linkedToNext(sockets, index)}
            disabled={disabled}
            onChange={(event) => {
              patch(withLink(sockets, index, event.target.checked));
            }}
          />
        )}
      </span>
    );
  }
  return (
    <div className="craft-row" aria-label="Socket controls">
      {coloredIndexes(sockets).map((index) => control(index))}
      {canAddSocket(sockets) && (
        <button
          type="button"
          aria-label="Add socket"
          disabled={disabled}
          onClick={() => {
            patch(withNewSocket(sockets));
          }}
        >
          +
        </button>
      )}
    </div>
  );
}

export { SocketColorControls };
