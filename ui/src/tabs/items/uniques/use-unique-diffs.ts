// The preview holds readonly unique item data.

import type { Game, ItemView } from "../../../backend/types";
import type { ItemSlotDiff } from "../card/slot-diff";
import type { PreviewEquipFn } from "../pool/use-item-diff-preview";
import type { UniqueRowData } from "./UniquePickerRow";
import { uniqueCompareSlots } from "./unique-items";
import { useEquipmentSlots } from "../doll/equipment-slots";
import { useItemDiffSections } from "../pool/use-item-diff-preview";

interface UniqueDiffTarget {
  readonly buildRevision: number;
  readonly game: Game;
  readonly items: readonly ItemView[] | undefined;
  readonly targetSlot: string;
  readonly useSecondWeaponSet: boolean;
}

/** Stat changes of equipping the previewed unique, for each slot that it fits. */
function useUniqueDiffs(
  onPreviewEquip: PreviewEquipFn | undefined,
  preview: UniqueRowData | undefined,
  target: UniqueDiffTarget,
): readonly ItemSlotDiff[] {
  const { buildRevision, game, items, targetSlot, useSecondWeaponSet } = target;
  const slots = useEquipmentSlots(game);
  return useItemDiffSections(onPreviewEquip, {
    items,
    rawText: preview?.raw,
    revision: buildRevision,
    slots: uniqueCompareSlots(game, { slots, targetSlot, useSecondWeaponSet }, preview),
  });
}

export { useUniqueDiffs };
export type { PreviewEquipFn } from "../pool/use-item-diff-preview";
