/** A choice of the `Socketed in:` drop-down: the label and the slot that it saves. */
interface GroupSlot {
  readonly label: string;
  readonly slot: string;
}

/** The `Socketed in:` choices after `None`, as upstream `groupSlotDropList` (`PoE` 1). */
const GROUP_SLOTS: readonly GroupSlot[] = [
  { label: "Weapon 1", slot: "Weapon 1" },
  { label: "Weapon 2", slot: "Weapon 2" },
  { label: "Weapon 1 (Swap)", slot: "Weapon 1 Swap" },
  { label: "Weapon 2 (Swap)", slot: "Weapon 2 Swap" },
  { label: "Helmet", slot: "Helmet" },
  { label: "Body Armour", slot: "Body Armour" },
  { label: "Gloves", slot: "Gloves" },
  { label: "Boots", slot: "Boots" },
  { label: "Amulet", slot: "Amulet" },
  { label: "Ring 1", slot: "Ring 1" },
  { label: "Ring 2", slot: "Ring 2" },
  { label: "Ring 3", slot: "Ring 3" },
  { label: "Belt", slot: "Belt" },
];

/** The choices for a group in `currentSlot`. A slot that is not a choice stays selectable. */
function groupSlotChoices(currentSlot: string | null): readonly GroupSlot[] {
  if (currentSlot === null || GROUP_SLOTS.some((choice) => choice.slot === currentSlot)) {
    return GROUP_SLOTS;
  }
  return [...GROUP_SLOTS, { label: currentSlot, slot: currentSlot }];
}

export { groupSlotChoices };
