// Sockets of gear reported by the backend.

import type { Game } from "../../../../backend/types";

const SOCKET_SLOT = /^(?<parent>.+) (?:Abyssal|Jewel) Socket (?<index>[1-9]\d*)$/u;

/** The parent slot and 1-based index of a gear socket slot name. */
function parseGearSocketSlot(
  slot: string,
): { readonly parent: string; readonly index: number } | undefined {
  const groups = SOCKET_SLOT.exec(slot)?.groups;
  if (groups?.["parent"] === undefined) {
    return undefined;
  }
  return { index: Number(groups["index"]), parent: groups["parent"] };
}

function gearSocketsByParent(slots: readonly string[]): ReadonlyMap<string, readonly string[]> {
  const sockets = new Map<string, string[]>();
  for (const slot of slots) {
    const socket = parseGearSocketSlot(slot);
    if (socket !== undefined) {
      const siblings = sockets.get(socket.parent) ?? [];
      siblings.push(slot);
      sockets.set(socket.parent, siblings);
    }
  }
  return sockets;
}

/** Accessible name of the sockets of a gear slot. */
function gearSocketsLabel(parent: string, game: Game): string {
  if (game === "poe1") {
    return `${parent} abyssal sockets`;
  }
  return `${parent} jewel sockets`;
}

export { gearSocketsByParent, gearSocketsLabel, parseGearSocketSlot };
