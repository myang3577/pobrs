// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, SyntheticEvent } from "react";
import type { Game } from "../../backend/types";
import { slotsForGame } from "../../header/game-metadata";
import { useState } from "react";

interface EquipCustomItemFormProps {
  readonly game: Game;
  readonly canEdit: boolean;
  readonly onEquip: (slot: string, rawText: string) => Promise<boolean>;
  readonly onEquipped: (slot: string) => void;
}

function resolveSlot(slots: readonly string[], current: string): string {
  if (slots.includes(current)) {
    return current;
  }
  return slots[0] ?? "Weapon 1";
}

/** Panel for pasting raw Path of Exile item text and equipping it into a chosen slot. */
function EquipCustomItemForm({
  game,
  canEdit,
  onEquip,
  onEquipped,
}: EquipCustomItemFormProps): JSX.Element {
  const slots = slotsForGame(game);
  const [slot, setSlot] = useState(slots[0] ?? "Weapon 1");
  const [rawText, setRawText] = useState("");
  const effectiveSlot = resolveSlot(slots, slot);

  async function handleSubmit(event: SyntheticEvent): Promise<void> {
    event.preventDefault();
    if (!canEdit || rawText.trim() === "") {
      return;
    }
    const ok = await onEquip(effectiveSlot, rawText);
    if (ok) {
      onEquipped(effectiveSlot);
      setRawText("");
    }
  }

  return (
    <form
      className="equip-custom-form"
      onSubmit={(event) => {
        void handleSubmit(event);
      }}
    >
      <h2>Paste / Equip Custom Item</h2>
      <div className="form-row">
        <label>
          Slot
          <select
            aria-label="Item slot"
            value={effectiveSlot}
            disabled={!canEdit}
            onChange={(event) => {
              setSlot(event.target.value);
            }}
          >
            {slots.map((entry) => (
              <option key={entry} value={entry}>
                {entry}
              </option>
            ))}
          </select>
        </label>
        <button type="submit" disabled={!canEdit || rawText.trim() === ""}>
          Equip
        </button>
      </div>
      <label>
        Paste item text
        <textarea
          aria-label="Custom item text"
          rows={5}
          value={rawText}
          disabled={!canEdit}
          placeholder="Paste Path of Exile item text..."
          onChange={(event) => {
            setRawText(event.target.value);
          }}
        />
      </label>
    </form>
  );
}

export { EquipCustomItemForm };
