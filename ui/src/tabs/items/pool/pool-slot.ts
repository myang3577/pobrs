import type { BuildItemView } from "../../../backend/types";

const FIRST_LINE_INDEX = 0;

const SLOT_HINTS: readonly (readonly [RegExp, string])[] = [
  [/\b(?:belt|sash|vise|obi)\b/iu, "Belt"],
  [/\b(?:amulet|talisman)\b/iu, "Amulet"],
  [/\b(?:ring|hoop)\b/iu, "Ring 1"],
  [/\b(?:helmet|circlet|mask|crown|hat|helm|hood|casque|cap)\b/iu, "Helmet"],
  [/\b(?:gloves|gauntlets|mitts|wraps|bracers)\b/iu, "Gloves"],
  [/\b(?:boots|greaves|slippers|shoes|sandals)\b/iu, "Boots"],
  [/\b(?:flask|tincture)\b/iu, "Flask 1"],
  [/\bcharm\b/iu, "Charm 1"],
  [/\b(?:shield|quiver|focus|buckler)\b/iu, "Weapon 2"],
  [
    /\b(?:body armour|plate|regalia|robe|cuirass|jacket|vest|coat|garb|doublet|brigandine|tunic|mail)\b/iu,
    "Body Armour",
  ],
  [
    /\b(?:bow|crossbow|sword|axe|mace|staff|warstaff|wand|claw|dagger|sceptre|spear|flail|rod)\b/iu,
    "Weapon 1",
  ],
];

/** Infers an equipment slot for hovering a non-jewel pool item to compute stat-diff previews. */
function inferPoolPreviewSlot(
  item: BuildItemView | undefined,
  slots: readonly string[],
): string | undefined {
  if (item === undefined || item.is_jewel) {
    return undefined;
  }
  const firstLine = item.raw.split("\n")[FIRST_LINE_INDEX] ?? "";
  const haystack = `${item.craft_state.base_name} ${item.title} ${firstLine}`;
  for (const [pattern, slot] of SLOT_HINTS) {
    if (pattern.test(haystack) && slots.includes(slot)) {
      if (item.equipped_slot === slot) {
        return undefined;
      }
      return slot;
    }
  }
  return undefined;
}

export { inferPoolPreviewSlot };
