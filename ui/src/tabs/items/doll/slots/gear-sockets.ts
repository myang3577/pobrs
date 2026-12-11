// Sockets of gear that hold jewels, like PoB's item slots: `<slot> Abyssal Socket N` in PoE 1 and
// `<slot> Jewel Socket N` in PoE 2.

import type { Game } from "../../../../backend/types";
import { parseItemDisplay } from "../../card/item-display";

type GearSocketKind = "Abyssal" | "Jewel";

/** Gear slots that can have sockets for jewels, in PoB order. */
const SHARED_PARENTS: readonly string[] = [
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

interface GearSocketRules {
  readonly kind: GearSocketKind;
  /** The letter of the socket in the `Sockets:` line. */
  readonly letter: string;
  readonly parents: readonly string[];
}

const SOCKET_RULES: Readonly<Record<Game, GearSocketRules>> = {
  poe1: { kind: "Abyssal", letter: "A", parents: SHARED_PARENTS },
  poe2: {
    kind: "Jewel",
    letter: "J",
    parents: [...SHARED_PARENTS, "Ring 1", "Ring 2", "Ring 3"],
  },
};

/** PoB creates 6 socket slots for each parent slot. */
const MAX_GEAR_SOCKETS = 6;
const FIRST_INDEX = 1;
const NONE = 0;
const SOCKET_SLOT = /^(?<parent>.+) (?:Abyssal|Jewel) Socket (?<index>[1-9]\d*)$/u;
const ABYSSAL_COUNT_MOD = /\bHas (?<count>\d+) Abyssal Sockets?\b/giu;
const SOCKETS_LINES = /^Sockets:(?<sockets>.*)$/gmu;

/** An item in a slot: an equipped item or a pool item with its equipped slot. */
interface SlottedItem {
  readonly slot: string;
  readonly raw: string;
}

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

function modAbyssalSockets(raw: string): number {
  const display = parseItemDisplay(raw);
  let sum = NONE;
  for (const mod of [...display.enchants, ...display.implicits, ...display.explicits]) {
    for (const match of mod.text.matchAll(ABYSSAL_COUNT_MOD)) {
      sum += Number(match.groups?.["count"]);
    }
  }
  return sum;
}

/**
 * Jewel socket count of item text: the sockets in the `Sockets:` line or, in `PoE` 1, the sum of
 * the active `Has N Abyssal Socket(s)` modifiers (after `Selected Variant` filtering).
 */
function gearSocketCountOf(game: Game, raw: string): number {
  const { letter } = SOCKET_RULES[game];
  let lettered = NONE;
  for (const match of raw.matchAll(SOCKETS_LINES)) {
    lettered += (match.groups?.["sockets"] ?? "").split(letter).length - FIRST_INDEX;
  }
  let modSum = NONE;
  if (game === "poe1") {
    modSum = modAbyssalSockets(raw);
  }
  return Math.min(Math.max(modSum, lettered), MAX_GEAR_SOCKETS);
}

function highestEquippedSockets(items: readonly SlottedItem[]): ReadonlyMap<string, number> {
  const highest = new Map<string, number>();
  for (const { slot } of items) {
    const socket = parseGearSocketSlot(slot);
    if (socket !== undefined) {
      highest.set(socket.parent, Math.max(highest.get(socket.parent) ?? NONE, socket.index));
    }
  }
  return highest;
}

/**
 * Jewel socket slot names of each gear slot. The count comes from the equipped item text and from
 * jewels already equipped in the sockets, so imported builds always show them.
 */
function gearSocketsByParent(
  game: Game,
  items: readonly SlottedItem[],
): ReadonlyMap<string, readonly string[]> {
  const sockets = new Map<string, readonly string[]>();
  const { kind, parents } = SOCKET_RULES[game];
  const equipped = highestEquippedSockets(items);
  for (const parent of parents) {
    const raw = items.find((item) => item.slot === parent)?.raw ?? "";
    const count = Math.max(gearSocketCountOf(game, raw), equipped.get(parent) ?? NONE);
    if (count > NONE) {
      sockets.set(
        parent,
        Array.from(
          { length: count },
          (_value, offset) => `${parent} ${kind} Socket ${offset + FIRST_INDEX}`,
        ),
      );
    }
  }
  return sockets;
}

/** Accessible name of the sockets of a gear slot. */
function gearSocketsLabel(parent: string, game: Game): string {
  return `${parent} ${SOCKET_RULES[game].kind.toLowerCase()} sockets`;
}

export { gearSocketCountOf, gearSocketsByParent, gearSocketsLabel, parseGearSocketSlot };
