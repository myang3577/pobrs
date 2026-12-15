import type {
  BuildView,
  ItemCraftState,
  ItemView,
  TreeJewelSocketView,
} from "../../../backend/types";
import {
  consumableSlotsForGame,
  isToggleableConsumableSlot,
  weaponSlotSet,
} from "../../../header/game-metadata";
import { equipmentSlots } from "../../items/slots/equipment-slots";
import { itemRarity } from "../../items/card/item-display";
import { parseGearSocketSlot } from "../../items/slots/gear-sockets";

const ONE = 1;
const THIRD_WEAPON_SET = 3;

const BASE_WEAPON_SLOTS: readonly string[] = [
  "Weapon 1",
  "Weapon 2",
  "Weapon 1 Swap",
  "Weapon 2 Swap",
];

const THIRD_WEAPON_SLOTS: readonly string[] = ["Weapon 1 Set 3", "Weapon 2 Set 3"];

const ARMOUR_AND_JEWELLERY_SLOTS: readonly string[] = [
  "Helmet",
  "Body Armour",
  "Gloves",
  "Boots",
  "Amulet",
  "Ring 1",
  "Ring 2",
  "Ring 3",
  "Belt",
];

interface PreviewGearEntry {
  readonly craftState: ItemCraftState | undefined;
  readonly inactive: boolean;
  readonly itemId: number;
  readonly key: string;
  readonly rarity: string;
  readonly raw: string;
  readonly slot: string;
  /** The item name that the Items tab shows. */
  readonly name: string;
}

interface IndexedSocketItem {
  readonly index: number;
  readonly item: ItemView;
}

function usesThirdWeaponSet(build: BuildView): boolean {
  return (
    build.game === "poe2" &&
    (build.weapon_set_count >= THIRD_WEAPON_SET || build.weapon_set === THIRD_WEAPON_SET)
  );
}

function isAllowedSlot(slot: string, includeThirdWeaponSet: boolean): boolean {
  if (includeThirdWeaponSet) {
    return true;
  }
  const parent = parseGearSocketSlot(slot)?.parent ?? slot;
  return weaponSlotSet(parent) !== THIRD_WEAPON_SET;
}

function orderedSlots(build: BuildView, includeThirdWeaponSet: boolean): readonly string[] {
  const weapons = [...BASE_WEAPON_SLOTS];
  if (includeThirdWeaponSet) {
    weapons.push(...THIRD_WEAPON_SLOTS);
  }
  return [...weapons, ...ARMOUR_AND_JEWELLERY_SLOTS, ...consumableSlotsForGame(build.game)];
}

/** The upstream item name of the item `itemId`, as the item list of the Items tab shows it. */
function itemName(build: BuildView, itemId: number): string | undefined {
  return build.all_items.find((entry) => entry.id === itemId)?.name;
}

function toEquippedEntry(build: BuildView, item: ItemView): PreviewGearEntry {
  return {
    craftState: item.craft_state,
    inactive: isToggleableConsumableSlot(build.game, item.slot) && !item.active,
    itemId: item.id,
    key: `slot:${item.slot}`,
    name: itemName(build, item.id) ?? item.title,
    rarity: itemRarity(item.raw).toLowerCase(),
    raw: item.raw,
    slot: item.slot,
  };
}

function gearSocketsForParent(items: readonly ItemView[], parent: string): readonly ItemView[] {
  const matched: IndexedSocketItem[] = [];
  for (const item of items) {
    const parsed = parseGearSocketSlot(item.slot);
    if (parsed?.parent === parent) {
      matched.push({ index: parsed.index, item });
    }
  }
  return matched.toSorted((left, right) => left.index - right.index).map((entry) => entry.item);
}

function hasEquippedParent(slot: string, items: readonly ItemView[]): boolean {
  const parsed = parseGearSocketSlot(slot);
  return parsed === undefined || items.some((item) => item.slot === parsed.parent);
}

function itemsForSlot(items: readonly ItemView[], slot: string): readonly ItemView[] {
  const main = items.find((item) => item.slot === slot);
  if (main === undefined) {
    return [];
  }
  return [main, ...gearSocketsForParent(items, slot)];
}

function collectEquippedEntries(build: BuildView): readonly PreviewGearEntry[] {
  const includeThird = usesThirdWeaponSet(build);
  const availableSlots = new Set(equipmentSlots(build.game, build));
  const inAvailableSlots = build.items.filter(
    (item) => availableSlots.has(item.slot) && isAllowedSlot(item.slot, includeThird),
  );
  const allowed = inAvailableSlots.filter((item) => hasEquippedParent(item.slot, inAvailableSlots));
  const ordered = orderedSlots(build, includeThird).flatMap((slot) => itemsForSlot(allowed, slot));
  const placed = new Set(ordered.map((item) => item.slot));
  const extras = allowed.filter((item) => !placed.has(item.slot));
  return [...ordered, ...extras].map((item) => toEquippedEntry(build, item));
}

function resolveSocketedJewel(
  build: BuildView,
  socket: TreeJewelSocketView,
  jewelNumber: number,
): PreviewGearEntry | undefined {
  if (socket.item_id === null) {
    return undefined;
  }
  const jewel = build.jewel_items.find((entry) => entry.id === socket.item_id);
  const poolItem = build.all_items.find((entry) => entry.id === socket.item_id);
  const raw = jewel?.raw ?? poolItem?.raw;
  const name = poolItem?.name ?? jewel?.title ?? socket.item_title;
  if (raw === undefined || name === null || name === undefined) {
    return undefined;
  }
  return {
    craftState: poolItem?.craft_state,
    inactive: false,
    itemId: socket.item_id,
    key: `jewel:${socket.node_id}`,
    name,
    rarity: itemRarity(raw).toLowerCase(),
    raw,
    slot: `Jewel ${jewelNumber}`,
  };
}

function collectTreeJewels(build: BuildView): readonly PreviewGearEntry[] {
  const socketed = build.jewel_sockets.filter((socket) => socket.item_id !== null);
  return socketed
    .map((socket, index) => resolveSocketedJewel(build, socket, index + ONE))
    .filter((entry): entry is PreviewGearEntry => entry !== undefined);
}

/** Equipped gear of the active item set in display order, followed by socketed tree jewels. */
function buildPreviewGear(build: BuildView): readonly PreviewGearEntry[] {
  return [...collectEquippedEntries(build), ...collectTreeJewels(build)];
}

export { buildPreviewGear };
export type { PreviewGearEntry };
