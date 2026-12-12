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
  /** Item text with what it takes from the equipped item of its slot. */
  readonly onMigrate: (rawText: string) => Promise<string>;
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
  /** Like `handlePick`, with what the item takes from the equipped item of its slot first. */
  readonly handleMigratedPick: (text: string, defaultSlot: string | null) => void;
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

interface PickTargets {
  readonly onMigrate: (rawText: string) => Promise<string>;
  readonly setNotice: (notice: string | undefined) => void;
  readonly setRawText: (text: string) => void;
  readonly setSlot: (slot: string) => void;
  readonly slots: readonly string[];
}

/**
 * Handlers that fill the form with picked item text, as is or with what it takes from the worn
 * item.
 */
function createPickHandlers(
  targets: PickTargets,
): Pick<EquipFormState, "handleMigratedPick" | "handlePick"> {
  const { onMigrate, setNotice, setRawText, setSlot, slots } = targets;
  function handlePick(text: string, defaultSlot: string | null): void {
    setRawText(text);
    setNotice(pickNotice(slots, defaultSlot));
    if (defaultSlot !== null && slots.includes(defaultSlot)) {
      setSlot(defaultSlot);
    }
  }
  async function pickMigrated(text: string, defaultSlot: string | null): Promise<void> {
    let migrated = text;
    try {
      migrated = await onMigrate(text);
    } catch {
      // The item keeps its own text.
    }
    handlePick(migrated, defaultSlot);
  }
  return {
    handleMigratedPick: (text, defaultSlot) => {
      void pickMigrated(text, defaultSlot);
    },
    handlePick,
  };
}

/**
 * State of the custom item form: item text, target slot, equip actions, and the Items tab
 * clipboard shortcuts. A pasted item fills the form and selects its first matching slot.
 */
function useEquipFormState(options: EquipFormOptions): EquipFormState {
  const { canEdit, game, onEquip, onEquipped, onMigrate } = options;
  const slots = useEquipmentSlots(game);
  const [slot, setSlot] = useState(slots[FIRST] ?? FALLBACK_SLOT);
  const [rawText, setRawText] = useState("");
  const [notice, setNotice] = useState<string>();
  const effectiveSlot = resolveSlot(slots, slot);

  const { handleMigratedPick, handlePick } = createPickHandlers({
    onMigrate,
    setNotice,
    setRawText,
    setSlot,
    slots,
  });

  const clipboardStatus = useItemClipboardShortcuts({
    enabled: canEdit,
    game,
    onPasteItem: handleMigratedPick,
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
    handleMigratedPick,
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
