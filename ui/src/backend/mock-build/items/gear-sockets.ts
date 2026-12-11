// Gear socket data for the browser mock.

import type { BuildView, Game, ItemView } from "../../types";
import { parseGearSocketSlot } from "../../../tabs/items/doll/slots/gear-sockets";
import { parseItemDisplay } from "../../../tabs/items/card/item-display";

const MAX_GEAR_SOCKETS = 6;
const FIRST_INDEX = 1;
const NONE = 0;
const ABYSSAL_COUNT_MOD = /\bHas (?<count>\d+) Abyssal Sockets?\b/giu;
const SOCKETS_LINES = /^Sockets:(?<sockets>.*)$/gmu;

const ABYSS_JEWEL_BASE = /\bEye Jewel$/u;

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
  let letter = "A";
  if (game === "poe2") {
    letter = "J";
  }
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

function mockGearSocketSlots(game: Game, items: readonly ItemView[]): readonly string[] {
  let kind = "Abyssal";
  if (game === "poe2") {
    kind = "Jewel";
  }
  return items.flatMap(({ raw, slot }) => {
    if (parseGearSocketSlot(slot) !== undefined) {
      return [];
    }
    return Array.from(
      { length: gearSocketCountOf(game, raw) },
      (_value, offset) => `${slot} ${kind} Socket ${offset + FIRST_INDEX}`,
    );
  });
}

function syncMockGearSockets(build: BuildView): BuildView {
  const parents = build.equipment_slots.filter((slot) => parseGearSocketSlot(slot) === undefined);
  const sockets = mockGearSocketSlots(
    build.game,
    build.items.filter(({ slot }) => parents.includes(slot)),
  );
  const all_items = build.all_items.map((item) => {
    if (!item.is_jewel) {
      return item;
    }
    const { base_name, rarity } = item.craft_state;
    let compatible_slots: readonly string[] = [];
    if (
      (build.game === "poe2" && rarity !== "UNIQUE") ||
      (build.game === "poe1" && ABYSS_JEWEL_BASE.test(base_name))
    ) {
      compatible_slots = sockets;
    }
    return { ...item, compatible_slots };
  });
  return { ...build, all_items, equipment_slots: [...parents, ...sockets] };
}

export { gearSocketCountOf, mockGearSocketSlots, syncMockGearSockets };
