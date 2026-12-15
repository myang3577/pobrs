// Resolves upstream PoE 1 `itemTypeIcons` (`ItemsTab.lua:22-41`) for item list and database rows.

import type { BuildItemView, Game } from "../../backend/types";
import { resolveUiIconUrl, useAssetManifest } from "./resolvers/asset-context-state";
import type { JSX } from "react";

const TYPE_TO_ICON: Readonly<Record<string, string>> = {
  Amulet: "icon_amulet",
  Belt: "icon_belt",
  "Body Armour": "icon_body_armour",
  Boots: "icon_boots",
  Bow: "icon_bow",
  Flask: "icon_flask",
  Gloves: "icon_gloves",
  Helmet: "icon_helmet",
  Jewel: "icon_jewel",
  Quiver: "icon_quiver",
  Ring: "icon_ring",
  Shield: "icon_shield",
  Tincture: "icon_flask",
};

const WEAPON_TYPES: ReadonlySet<string> = new Set([
  "Claw",
  "Crossbow",
  "Dagger",
  "Fishing Rod",
  "Flail",
  "One Handed Axe",
  "One Handed Mace",
  "One Handed Sword",
  "Rune Dagger",
  "Sceptre",
  "Spear",
  "Staff",
  "Talisman",
  "Trap",
  "Two Handed Axe",
  "Two Handed Mace",
  "Two Handed Sword",
  "Wand",
  "Warstaff",
]);

const BOW_RE = /\bbow\b/iu;
const QUIVER_RE = /\bquiver\b/iu;
const SHIELD_RE = /\b(?:shield|buckler)\b/iu;

function iconKeyForItemType(itemType: string): string | undefined {
  const direct = TYPE_TO_ICON[itemType];
  if (direct !== undefined) {
    return direct;
  }
  if (
    itemType.startsWith("One Hand") ||
    itemType.startsWith("Two Hand") ||
    WEAPON_TYPES.has(itemType)
  ) {
    return "icon_weapon";
  }
  return undefined;
}

function iconKeyForWeaponSlot(hint: string, slot: string): string {
  if (BOW_RE.test(hint)) {
    return "icon_bow";
  }
  if (QUIVER_RE.test(hint)) {
    return "icon_quiver";
  }
  if (SHIELD_RE.test(hint)) {
    return "icon_shield";
  }
  if (slot.startsWith("Weapon 2")) {
    return "icon_shield";
  }
  return "icon_weapon";
}

function iconKeyForBuildItem(item: BuildItemView): string | undefined {
  if (item.is_jewel) {
    return "icon_jewel";
  }
  const [slot = ""] = item.compatible_slots;
  if (slot.startsWith("Weapon 1") || slot.startsWith("Weapon 2")) {
    return iconKeyForWeaponSlot(`${item.craft_state.base_name} ${item.title}`, slot);
  }
  if (slot.startsWith("Ring ")) {
    return "icon_ring";
  }
  if (slot.startsWith("Flask ")) {
    return "icon_flask";
  }
  return TYPE_TO_ICON[slot];
}

interface ItemTypeIconProps {
  readonly game: Game;
  readonly itemType?: string | undefined;
  readonly buildItem?: BuildItemView | undefined;
}

function resolveItemIconKey(
  itemType: string | undefined,
  buildItem: BuildItemView | undefined,
): string | undefined {
  if (itemType !== undefined) {
    return iconKeyForItemType(itemType);
  }
  if (buildItem !== undefined) {
    return iconKeyForBuildItem(buildItem);
  }
  return undefined;
}

/** Small item class icon shown left of PoE 1 item list and database rows, as upstream. */
function ItemTypeIcon({ game, itemType, buildItem }: ItemTypeIconProps): JSX.Element | undefined {
  const assets = useAssetManifest();
  if (game !== "poe1") {
    return undefined;
  }
  const key = resolveItemIconKey(itemType, buildItem);
  if (key === undefined) {
    return undefined;
  }
  const url = resolveUiIconUrl(assets, key);
  if (url === undefined) {
    return undefined;
  }
  return <img className="item-list-icon" src={url} alt="" aria-hidden="true" />;
}

export { ItemTypeIcon };
