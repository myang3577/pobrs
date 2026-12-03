// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BaseItemOption, Game, UniqueItemOption } from "../../backend/types";
import type { JSX, SyntheticEvent } from "react";
import { BaseItemPicker } from "./BaseItemPicker";
import { SlotSelect } from "./SlotSelect";
import { UniqueBrowser } from "./UniqueBrowser";
import { slotsForGame } from "../../header/game-metadata";
import { useGameList } from "../use-game-list";
import { useState } from "react";

interface EquipCustomItemFormProps {
  readonly game: Game;
  readonly loaded: boolean;
  readonly listBaseItems: (game: Game) => Promise<readonly BaseItemOption[]>;
  readonly listUniques: (game: Game) => Promise<readonly UniqueItemOption[]>;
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
  loaded,
  listBaseItems,
  listUniques,
  canEdit,
  onEquip,
  onEquipped,
}: EquipCustomItemFormProps): JSX.Element {
  const slots = slotsForGame(game);
  const [slot, setSlot] = useState(slots[0] ?? "Weapon 1");
  const [rawText, setRawText] = useState("");
  const effectiveSlot = resolveSlot(slots, slot);
  const [creating, setCreating] = useState(false);
  const [notice, setNotice] = useState<string>();
  const bases = useGameList(listBaseItems, game, { enabled: creating, loaded });

  function handlePick(text: string, defaultSlot: string | null): void {
    setRawText(text);
    if (defaultSlot !== null && slots.includes(defaultSlot)) {
      setSlot(defaultSlot);
      setNotice(undefined);
    } else {
      setNotice("This item has no default slot. Choose a slot before you equip it.");
    }
  }

  async function handleSubmit(event: SyntheticEvent): Promise<void> {
    event.preventDefault();
    if (!canEdit || rawText.trim() === "") {
      return;
    }
    const ok = await onEquip(effectiveSlot, rawText);
    if (ok) {
      onEquipped(effectiveSlot);
      setRawText("");
      setNotice(undefined);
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
        <SlotSelect slots={slots} value={effectiveSlot} disabled={!canEdit} onChange={setSlot} />
        <button type="submit" disabled={!canEdit || rawText.trim() === ""}>
          Equip
        </button>
      </div>
      {notice !== undefined && (
        <p className="muted" role="status">
          {notice}
        </p>
      )}
      <button
        type="button"
        aria-expanded={creating}
        disabled={!canEdit}
        onClick={() => {
          setCreating(!creating);
        }}
      >
        Create from Base
      </button>
      {creating && <BaseItemPicker bases={bases} onPick={handlePick} />}
      <UniqueBrowser
        game={game}
        loaded={loaded}
        listUniques={listUniques}
        disabled={!canEdit}
        onPick={handlePick}
      />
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
