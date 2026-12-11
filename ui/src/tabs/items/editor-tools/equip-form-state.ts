// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game } from "../../../backend/types";
import type { SyntheticEvent } from "react";
import { useEquipmentSlots } from "../doll/slots/equipment-slots";
import { useItemClipboardShortcuts } from "../card/clipboard/use-item-clipboard-shortcuts";
import { useState } from "react";

const FALLBACK_SLOT = "Weapon 1";
const FIRST = 0;

interface EquipFormOptions {
  readonly canEdit: boolean;
  readonly game: Game;
  readonly onEquip: (slot: string, rawText: string) => Promise<boolean>;
  readonly onEquipped: (slot: string) => void;
}

interface EquipFormState {
  /** Feedback of the last Items tab copy or paste shortcut. */
  readonly clipboardStatus: string | undefined;
  readonly effectiveSlot: string;
  readonly notice: string | undefined;
  readonly rawText: string;
  readonly slots: readonly string[];
  readonly setRawText: (text: string) => void;
  readonly handleDirectEquip: (slot: string, rawText: string) => Promise<boolean>;
  readonly handleSlotChange: (slot: string) => void;
  readonly handlePick: (text: string, defaultSlot: string | null) => void;
  readonly handleSubmit: (event: SyntheticEvent) => Promise<void>;
}

function resolveSlot(slots: readonly string[], current: string): string {
  if (slots.includes(current)) {
    return current;
  }
  return slots[FIRST] ?? FALLBACK_SLOT;
}

function pickNotice(slots: readonly string[], defaultSlot: string | null): string | undefined {
  if (defaultSlot !== null && slots.includes(defaultSlot)) {
    return undefined;
  }
  return "This item has no default slot. Choose a slot before you equip it.";
}

/**
 * State of the custom item form: item text, target slot, equip actions, and the Items tab
 * clipboard shortcuts. A pasted item fills the form and selects its first matching slot.
 */
function useEquipFormState(options: EquipFormOptions): EquipFormState {
  const { canEdit, game, onEquip, onEquipped } = options;
  const slots = useEquipmentSlots(game);
  const [slot, setSlot] = useState(slots[FIRST] ?? FALLBACK_SLOT);
  const [rawText, setRawText] = useState("");
  const [notice, setNotice] = useState<string>();
  const effectiveSlot = resolveSlot(slots, slot);

  function handlePick(text: string, defaultSlot: string | null): void {
    setRawText(text);
    setNotice(pickNotice(slots, defaultSlot));
    if (defaultSlot !== null && slots.includes(defaultSlot)) {
      setSlot(defaultSlot);
    }
  }

  const clipboardStatus = useItemClipboardShortcuts({
    enabled: canEdit,
    game,
    onPasteItem: handlePick,
  });

  async function handleDirectEquip(targetSlot: string, text: string): Promise<boolean> {
    if (!canEdit || !slots.includes(targetSlot)) {
      return false;
    }
    const ok = await onEquip(targetSlot, text);
    if (ok) {
      onEquipped(targetSlot);
    }
    return ok;
  }

  return {
    clipboardStatus,
    effectiveSlot,
    handleDirectEquip,
    handlePick,
    handleSlotChange: setSlot,
    handleSubmit: async (event) => {
      event.preventDefault();
      if (canEdit && rawText.trim() !== "" && (await onEquip(effectiveSlot, rawText))) {
        onEquipped(effectiveSlot);
        setRawText("");
        setNotice(undefined);
      }
    },
    notice,
    rawText,
    setRawText,
    slots,
  };
}

export { useEquipFormState };
