import type { Game, GameAssetManifest } from "../../../backend/types";
import { resolveUiIconUrl } from "./asset-context-state";

const HINT_START_LINE = 0;
const HINT_LINE_COUNT = 4;

interface SlotItemHint {
  readonly raw?: string | undefined;
  readonly title?: string | undefined;
}

interface SlotLookupInput {
  readonly slot: string;
  readonly item?: SlotItemHint | undefined;
}

const BOW_PATTERN = /\b(?:crossbow|bow)\b/iu;
const QUIVER_PATTERN = /\bquiver\b/iu;
const SHIELD_PATTERN = /\b(?:shield|buckler|focus)\b/iu;

function itemHintText(item: SlotItemHint | undefined): string {
  if (item === undefined) {
    return "";
  }
  const firstLines = (item.raw ?? "")
    .split(/\r?\n/u)
    .slice(HINT_START_LINE, HINT_LINE_COUNT)
    .join(" ");
  return `${item.title ?? ""} ${firstLines}`;
}

function swapPair(
  isSwap: boolean,
  swapKeys: readonly string[],
  mainKeys: readonly string[],
): readonly string[] {
  if (isSwap) {
    return swapKeys;
  }
  return mainKeys;
}

function primaryWeaponKeys(isSwap: boolean, hint: string): readonly string[] {
  if (BOW_PATTERN.test(hint)) {
    return swapPair(isSwap, ["icon_bow", "icon_weapon_swap"], ["icon_bow", "icon_weapon"]);
  }
  return swapPair(isSwap, ["icon_weapon_swap", "icon_weapon"], ["icon_weapon"]);
}

function offhandWeaponKeys(isSwap: boolean, hint: string): readonly string[] {
  if (QUIVER_PATTERN.test(hint)) {
    return swapPair(
      isSwap,
      ["icon_quiver", "icon_weapon_2_swap"],
      ["icon_quiver", "icon_weapon_2"],
    );
  }
  if (SHIELD_PATTERN.test(hint)) {
    return swapPair(isSwap, ["icon_shield_swap", "icon_shield"], ["icon_shield"]);
  }
  return swapPair(isSwap, ["icon_weapon_2_swap", "icon_weapon_2"], ["icon_weapon_2"]);
}

function resolveWeaponSlotKeys(slot: string, hint: string): readonly string[] {
  const isSwap = slot.endsWith(" Swap");
  if (slot.startsWith("Weapon 1")) {
    return primaryWeaponKeys(isSwap, hint);
  }
  return offhandWeaponKeys(isSwap, hint);
}

const STATIC_SLOT_KEYS: Readonly<Record<string, readonly string[]>> = {
  Amulet: ["icon_amulet"],
  Belt: ["icon_belt"],
  "Body Armour": ["icon_body_armour"],
  Boots: ["icon_boots"],
  Gloves: ["icon_gloves"],
  Helmet: ["icon_helmet"],
  "Ring 1": ["icon_ring_left", "icon_ring"],
  "Ring 2": ["icon_ring_right", "icon_ring"],
  "Ring 3": ["icon_ring_right", "icon_ring"],
};

/**
 * Returns candidate `manifest.ui_icons` keys for an equipment or jewel slot, picking bow, shield,
 * or quiver silhouettes when the equipped item's base/category matches.
 */
function resolveSlotIconCandidates(slot: string, item?: SlotItemHint): readonly string[] {
  if (slot.startsWith("Weapon 1") || slot.startsWith("Weapon 2")) {
    return resolveWeaponSlotKeys(slot, itemHintText(item));
  }
  const exact = STATIC_SLOT_KEYS[slot];
  if (exact !== undefined) {
    return exact;
  }
  if (slot.startsWith("Flask ") || slot.startsWith("Charm ")) {
    return ["icon_flask"];
  }
  if (slot === "Jewel" || slot.startsWith("Jewel ")) {
    return ["icon_jewel"];
  }
  return [];
}

/** Resolves the best available `pobrs-asset://` silhouette icon URL for an equipment slot. */
function resolveSlotIconUrl(
  game: Game,
  manifest: GameAssetManifest | undefined,
  lookup: SlotLookupInput,
): string | undefined {
  for (const key of resolveSlotIconCandidates(lookup.slot, lookup.item)) {
    const url = resolveUiIconUrl(game, manifest, key);
    if (url !== undefined) {
      return url;
    }
  }
  return undefined;
}

export { resolveSlotIconCandidates, resolveSlotIconUrl };
export type { SlotItemHint };
