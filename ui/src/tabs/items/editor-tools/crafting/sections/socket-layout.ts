// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Socket layouts of item text: `R-G-B B` in `PoE` 1, `S S J` in `PoE` 2.

import type { SocketLimits } from "../../../../../backend/types";

/** A socket of a `PoE` 1 item: its colour and the linked group that it is in. */
interface Socket {
  readonly color: string;
  readonly group: number;
}

/** The colours of the socket drop-downs of upstream `ItemsTab` (`socketDropList`). */
const SOCKET_COLORS: readonly string[] = ["R", "G", "B", "W"];

/** Most sockets of a `PoE` 2 item of each kind. */
const MAX_SOCKETS = 6;

const ABYSSAL = "A";
const FIRST_GROUP = 0;
const NEXT = 1;

/** The sockets of a `PoE` 1 layout such as `R-G-B B`. */
function parseSockets(layout: string): readonly Socket[] {
  return layout
    .trim()
    .split(/\s+/u)
    .filter((group) => group !== "")
    .flatMap((group, index) =>
      group
        .split("-")
        .filter((color) => color !== "")
        .map((color) => ({ color: color.toUpperCase(), group: index })),
    );
}

/** The `PoE` 1 layout of `sockets`. */
function formatSockets(sockets: readonly Socket[]): string {
  const groups = new Map<number, string[]>();
  for (const socket of sockets) {
    const colors = groups.get(socket.group) ?? [];
    colors.push(socket.color);
    groups.set(socket.group, colors);
  }
  return [...groups.values()].map((colors) => colors.join("-")).join(" ");
}

/** Whether the socket has a colour drop-down: abyssal sockets have none. */
function isColored(socket: Socket): boolean {
  return socket.color !== ABYSSAL;
}

/** A map of sockets that moves the group of each socket after `index` by `shift`. */
function shiftAfter(index: number, shift: number): (socket: Socket, at: number) => Socket {
  return (socket, at) => {
    if (at <= index) {
      return socket;
    }
    return { color: socket.color, group: socket.group + shift };
  };
}

/** `sockets` with the socket at `index` in `color`. */
function withColor(sockets: readonly Socket[], index: number, color: string): readonly Socket[] {
  return sockets.map((socket, at) => {
    if (at !== index) {
      return socket;
    }
    return { color, group: socket.group };
  });
}

/** `sockets` with the socket at `index` linked to the next socket, or unlinked from it. */
function withLink(sockets: readonly Socket[], index: number, linked: boolean): readonly Socket[] {
  const next = sockets[index + NEXT];
  const current = sockets[index];
  if (next === undefined || current === undefined || (next.group === current.group) === linked) {
    return sockets;
  }
  let delta = NEXT;
  if (linked) {
    delta = -NEXT;
  }
  const shift = shiftAfter(index, delta);
  return sockets.map((socket, at) => shift(socket, at));
}

/**
 * `sockets` with a new unlinked socket of the base colour before the abyssal sockets, as the "+"
 * button adds it.
 */
function withNewSocket(sockets: readonly Socket[], limits: SocketLimits): readonly Socket[] {
  const insertAt = sockets.length - limits.abyssal;
  const previous = sockets[insertAt - NEXT];
  const added: Socket = {
    color: limits.new_color,
    group: (previous?.group ?? FIRST_GROUP - NEXT) + NEXT,
  };
  const after = sockets
    .slice(insertAt)
    .map((socket) => ({ color: socket.color, group: socket.group + NEXT }));
  return [...sockets.slice(FIRST_GROUP, insertAt), added, ...after];
}

/** Whether the "+" button can add a socket: the item has fewer sockets than its limit. */
function canAddSocket(sockets: readonly Socket[], limits: SocketLimits): boolean {
  return sockets.length < limits.selectable + limits.abyssal;
}

/** The rune (`S`) and jewel (`J`) socket counts of a `PoE` 2 layout. */
function socketCounts(layout: string): { readonly jewels: number; readonly runes: number } {
  const upper = layout.toUpperCase();
  return {
    jewels: (upper.match(/J/gu) ?? []).length,
    runes: (upper.match(/S/gu) ?? []).length,
  };
}

/** The `PoE` 2 layout of the counts. */
function formatSocketCounts(runes: number, jewels: number): string {
  return [
    ...Array.from({ length: runes }, () => "S"),
    ...Array.from({ length: jewels }, () => "J"),
  ].join(" ");
}

export {
  MAX_SOCKETS,
  SOCKET_COLORS,
  canAddSocket,
  formatSocketCounts,
  formatSockets,
  isColored,
  parseSockets,
  socketCounts,
  withColor,
  withLink,
  withNewSocket,
};
export type { Socket };
