// The mark between the two items of a row (`getSlotDiffLabel` of upstream `TradeHelpers.lua`).

import type { ItemSide } from "./item-rows";

type SlotDiff = "different" | "empty" | "extra" | "match" | "missing";

const SLOT_DIFF_TEXT: Readonly<Record<SlotDiff, string>> = {
  different: "(different)",
  empty: "(both empty)",
  extra: "(extra)",
  match: "(match)",
  missing: "(missing)",
};

/** How the item of the active build relates to the item of the compared build. */
function slotDiff(primary: ItemSide | undefined, compared: ItemSide | undefined): SlotDiff {
  if (primary === undefined && compared === undefined) {
    return "empty";
  }
  if (primary === undefined) {
    return "missing";
  }
  if (compared === undefined) {
    return "extra";
  }
  if (primary.title === compared.title) {
    return "match";
  }
  return "different";
}

export { SLOT_DIFF_TEXT, slotDiff };
