// The demo edits mirror the Rust commands, including their error text.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildItemView, BuildView, JewelItemView } from "../types";
import { parseMockItemControls, parseMockItemCraftState } from "./item-controls";
import { compatibleSlotsForItem } from "../../header/item-slots";
import { slotsForGame } from "../../header/game-metadata";

const PLAIN_JEWEL_BASES: ReadonlySet<string> = new Set(["Diamond", "Emerald", "Ruby", "Sapphire"]);
const NON_JEWEL_TYPES: ReadonlySet<string> = new Set([
  "Amulet",
  "Belt",
  "Charm",
  "Flask",
  "Ring",
  "Talisman",
]);

function itemTitleFromRaw(raw: string): string {
  const lines: string[] = [];
  for (const rawLine of raw.split("\n")) {
    const line = rawLine.trim();
    if (line === "--------") {
      break;
    }
    if (line !== "" && !line.startsWith("Item Class:") && !line.startsWith("Rarity:")) {
      lines.push(line);
      if (lines.length === 2) {
        break;
      }
    }
  }
  return lines.join(" — ") || "Custom Item";
}

function headerLineIsJewel(line: string): boolean {
  if (
    line.endsWith(" Jewel") ||
    line.endsWith(" Jewels") ||
    PLAIN_JEWEL_BASES.has(line) ||
    line.startsWith("Time-Lost ")
  ) {
    return true;
  }
  const words = line.split(/\s+/u);
  return words.some(
    (word, index) => PLAIN_JEWEL_BASES.has(word) && !NON_JEWEL_TYPES.has(words[index + 1] ?? ""),
  );
}

function classifyItemClass(line: string): "jewel" | "non-jewel" {
  if (line.includes("Jewel")) {
    return "jewel";
  }
  return "non-jewel";
}

function parseJewelHeader(raw: string): {
  readonly classDecision: "jewel" | "non-jewel" | "none";
  readonly header: readonly string[];
} {
  let classDecision: "jewel" | "non-jewel" | "none" = "none";
  const header: string[] = [];
  for (const rawLine of raw.split("\n")) {
    const line = rawLine.trim();
    if (line === "--------" || header.length === 2) {
      break;
    }
    if (line.startsWith("Item Class:")) {
      classDecision = classifyItemClass(line);
    } else if (line !== "" && !line.startsWith("Rarity:")) {
      header.push(line);
    }
  }
  return { classDecision, header };
}

function isMockJewelText(raw: string): boolean {
  const { classDecision, header } = parseJewelHeader(raw);
  if (classDecision === "non-jewel") {
    return false;
  }
  if (classDecision === "jewel") {
    return true;
  }
  return header.some((line) => headerLineIsJewel(line));
}

function nextItemId(allItems: readonly BuildItemView[]): number {
  let maxId = 0;
  for (const item of allItems) {
    if (item.id > maxId) {
      maxId = item.id;
    }
  }
  return maxId + 1;
}

function syncJewelItems(allItems: readonly BuildItemView[]): readonly JewelItemView[] {
  return allItems.filter((item) => item.is_jewel).map(({ id, raw, title }) => ({ id, raw, title }));
}

function requireItemText(rawText: string): string {
  const trimmed = rawText.trim();
  if (trimmed === "") {
    throw new Error("item text is empty");
  }
  return trimmed;
}

function addItem(build: BuildView, rawText: string): BuildView {
  const trimmed = requireItemText(rawText);
  const craft_state = parseMockItemCraftState(build.game, trimmed);
  const is_jewel = isMockJewelText(trimmed);
  const nextEntry: BuildItemView = {
    compatible_slots: compatibleSlotsForItem({
      baseName: craft_state.base_name,
      game: build.game,
      isJewel: is_jewel,
      raw: trimmed,
    }),
    controls: parseMockItemControls(build.game, trimmed),
    craft_state,
    equipped_slot: null,
    id: nextItemId(build.all_items),
    is_jewel,
    raw: trimmed,
    title: itemTitleFromRaw(trimmed),
    used_in_sets: [],
    used_in_specs: [],
  };
  const all_items = [...build.all_items, nextEntry];
  return { ...build, all_items, jewel_items: syncJewelItems(all_items) };
}

function withActiveSet(sets: readonly number[], activeSet: number): readonly number[] {
  if (sets.includes(activeSet)) {
    return sets;
  }
  return [...sets, activeSet];
}

function requireCompatiblePoolItem(
  build: BuildView,
  itemId: number,
  trimmedSlot: string,
): BuildItemView {
  if (!slotsForGame(build.game).includes(trimmedSlot)) {
    throw new Error(`invalid ${build.game} item slot '${trimmedSlot}'`);
  }
  const target = build.all_items.find((item) => item.id === itemId);
  if (target === undefined) {
    throw new Error(`item ${itemId} not found in the active build`);
  }
  if (!target.compatible_slots.includes(trimmedSlot)) {
    throw new Error(`cannot equip ${target.title} into slot '${trimmedSlot}'`);
  }
  return target;
}

function equipPoolItem(build: BuildView, itemId: number, slot: string): BuildView {
  const trimmedSlot = slot.trim();
  const target = requireCompatiblePoolItem(build, itemId, trimmedSlot);
  const all_items = build.all_items.map((item) => {
    if (item.id === itemId) {
      return {
        ...item,
        equipped_slot: trimmedSlot,
        used_in_sets: withActiveSet(item.used_in_sets, build.active_item_set),
      };
    }
    if (item.equipped_slot === trimmedSlot) {
      return {
        ...item,
        equipped_slot: null,
        used_in_sets: item.used_in_sets.filter((setId) => setId !== build.active_item_set),
      };
    }
    return item;
  });
  const nextEquipped = {
    active: true,
    craft_state: target.craft_state,
    id: target.id,
    raw: target.raw,
    slot: trimmedSlot,
    title: target.title,
  };
  const withoutPrev = build.items.filter((item) => item.slot !== trimmedSlot && item.id !== itemId);
  return { ...build, all_items, items: [...withoutPrev, nextEquipped] };
}

function duplicatePoolItem(build: BuildView, itemId: number): BuildView {
  const source = build.all_items.find((item) => item.id === itemId);
  if (source === undefined) {
    throw new Error(`item ${itemId} not found in the active build`);
  }
  const copy: BuildItemView = {
    ...source,
    equipped_slot: null,
    id: nextItemId(build.all_items),
    used_in_sets: [],
    used_in_specs: [],
  };
  const all_items = [...build.all_items, copy];
  return { ...build, all_items, jewel_items: syncJewelItems(all_items) };
}

function updateSocketsForItem(
  sockets: BuildView["jewel_sockets"],
  itemId: number,
  next: { readonly isJewel: boolean; readonly title: string },
): BuildView["jewel_sockets"] {
  return sockets.map((socket) => {
    if (socket.item_id !== itemId) {
      return socket;
    }
    if (!next.isJewel) {
      return { ...socket, item_id: null, item_title: null };
    }
    return { ...socket, item_title: next.title };
  });
}

function updateItemById(build: BuildView, itemId: number, rawText: string): BuildView {
  const trimmed = requireItemText(rawText);
  const existing = build.all_items.find((item) => item.id === itemId);
  if (existing === undefined) {
    throw new Error(`item ${itemId} not found in the active build`);
  }
  const title = itemTitleFromRaw(trimmed);
  const isJewel = isMockJewelText(trimmed);
  const craft_state = parseMockItemCraftState(build.game, trimmed);
  const all_items = build.all_items.map((item) => {
    if (item.id === itemId) {
      return {
        ...item,
        compatible_slots: compatibleSlotsForItem({
          baseName: craft_state.base_name,
          game: build.game,
          isJewel,
          raw: trimmed,
        }),
        controls: parseMockItemControls(build.game, trimmed),
        craft_state,
        is_jewel: isJewel,
        raw: trimmed,
        title,
      };
    }
    return item;
  });
  return {
    ...build,
    all_items,
    items: build.items.map((item) => {
      if (item.slot === existing.equipped_slot) {
        return { ...item, craft_state, raw: trimmed, title };
      }
      return item;
    }),
    jewel_items: syncJewelItems(all_items),
    jewel_sockets: updateSocketsForItem(build.jewel_sockets, itemId, { isJewel, title }),
  };
}

function deleteItem(build: BuildView, itemId: number): BuildView {
  const existing = build.all_items.find((item) => item.id === itemId);
  if (existing === undefined) {
    throw new Error(`item ${itemId} not found in the active build`);
  }
  const all_items = build.all_items.filter((item) => item.id !== itemId);
  const items = build.items.filter((item) => item.slot !== existing.equipped_slot);
  const jewel_sockets = updateSocketsForItem(build.jewel_sockets, itemId, {
    isJewel: false,
    title: "",
  });
  return { ...build, all_items, items, jewel_items: syncJewelItems(all_items), jewel_sockets };
}

export {
  addItem,
  deleteItem,
  duplicatePoolItem,
  equipPoolItem,
  isMockJewelText,
  itemTitleFromRaw,
  nextItemId,
  syncJewelItems,
  updateItemById,
};
