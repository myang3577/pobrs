// Abyssal socket sub-slots of PoE 1 gear, like PoB's `<slot> Abyssal Socket N` item slots.

import type { Game } from "../../../backend/types";
import { parseItemDisplay } from "../card/item-display";

/** Gear slots that can have abyssal sockets, in PoB order. */
const ABYSSAL_PARENT_SLOTS: readonly string[] = [
  "Weapon 1",
  "Weapon 2",
  "Weapon 1 Swap",
  "Weapon 2 Swap",
  "Helmet",
  "Body Armour",
  "Gloves",
  "Boots",
  "Belt",
];

/** PoB creates 6 abyssal socket slots for each parent slot. */
const MAX_ABYSSAL_SOCKETS = 6;
const SOCKET_MARKER = " Abyssal Socket ";
const FIRST_INDEX = 1;
const NONE = 0;
const SOCKET_COUNT_MOD = /\bHas (?<count>\d+) Abyssal Sockets?\b/giu;
const SOCKETS_LINE = /^Sockets:(?<sockets>.*)$/mu;
const NOT_ABYSSAL_SOCKET = /[^A]/gu;

/** An item in a slot: an equipped item or a pool item with its equipped slot. */
interface SlottedItem {
  readonly slot: string;
  readonly raw: string;
}

/** The slot name of abyssal socket `index` (1-based) of `parent`. */
function abyssalSocketSlot(parent: string, index: number): string {
  return `${parent}${SOCKET_MARKER}${index}`;
}

/** The parent slot and 1-based socket index of an abyssal socket slot name. */
function parseAbyssalSocketSlot(
  slot: string,
): { readonly parent: string; readonly index: number } | undefined {
  const at = slot.indexOf(SOCKET_MARKER);
  if (at < NONE) {
    return undefined;
  }
  const parent = slot.slice(NONE, at);
  const index = Number(slot.slice(at + SOCKET_MARKER.length));
  if (!ABYSSAL_PARENT_SLOTS.includes(parent) || !Number.isInteger(index) || index < FIRST_INDEX) {
    return undefined;
  }
  return { index, parent };
}

function modAbyssalSockets(raw: string): number {
  const display = parseItemDisplay(raw);
  let sum = NONE;
  for (const mod of [...display.enchants, ...display.implicits, ...display.explicits]) {
    for (const match of mod.text.matchAll(SOCKET_COUNT_MOD)) {
      sum += Number(match.groups?.["count"]);
    }
  }
  return sum;
}

/**
 * Abyssal socket count of item text: the sum of active `Has N Abyssal Socket(s)` modifiers
 * (after `Selected Variant` filtering) or the number of `A` sockets in the `Sockets:` line.
 */
function abyssalSocketCountOf(raw: string): number {
  const modSum = modAbyssalSockets(raw);
  const sockets = SOCKETS_LINE.exec(raw)?.groups?.["sockets"] ?? "";
  const lettered = sockets.replaceAll(NOT_ABYSSAL_SOCKET, "").length;
  return Math.min(Math.max(modSum, lettered), MAX_ABYSSAL_SOCKETS);
}

function highestEquippedSockets(items: readonly SlottedItem[]): ReadonlyMap<string, number> {
  const highest = new Map<string, number>();
  for (const { slot } of items) {
    const socket = parseAbyssalSocketSlot(slot);
    if (socket !== undefined) {
      highest.set(socket.parent, Math.max(highest.get(socket.parent) ?? NONE, socket.index));
    }
  }
  return highest;
}

/**
 * Abyssal socket slot names of each PoE 1 gear slot. The count comes from the equipped item
 * text and from jewels already equipped in the sockets, so imported builds always show them.
 */
function abyssalSocketsByParent(
  game: Game,
  items: readonly SlottedItem[],
): ReadonlyMap<string, readonly string[]> {
  const sockets = new Map<string, readonly string[]>();
  if (game !== "poe1") {
    return sockets;
  }
  const equipped = highestEquippedSockets(items);
  for (const parent of ABYSSAL_PARENT_SLOTS) {
    const raw = items.find((item) => item.slot === parent)?.raw ?? "";
    const count = Math.max(abyssalSocketCountOf(raw), equipped.get(parent) ?? NONE);
    if (count > NONE) {
      sockets.set(
        parent,
        Array.from({ length: count }, (_value, offset) =>
          abyssalSocketSlot(parent, offset + FIRST_INDEX),
        ),
      );
    }
  }
  return sockets;
}

/** Whether `slot` is an abyssal socket of a gear slot. */
function isAbyssalSocketSlot(slot: string): boolean {
  return parseAbyssalSocketSlot(slot) !== undefined;
}

export {
  abyssalSocketCountOf,
  abyssalSocketsByParent,
  isAbyssalSocketSlot,
  parseAbyssalSocketSlot,
};
