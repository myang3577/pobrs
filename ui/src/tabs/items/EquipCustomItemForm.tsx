// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BaseItemOption, Game, UniqueItemOption } from "../../backend/types";
import type { JSX, SyntheticEvent } from "react";
import { BaseItemPicker } from "./base-picker/BaseItemPicker";
import { ItemDiffBadges } from "./pool/ItemDiffBadges";
import type { PreviewEquipFn } from "./pool/use-item-diff-preview";
import type { RankUniquesFn } from "./uniques/use-unique-ranking";
import { SlotSelect } from "./SlotSelect";
import { UniqueBrowser } from "./uniques/UniqueBrowser";
import { slotsForGame } from "../../header/game-metadata";
import { useGameList } from "../use-game-list";
import { useItemDiffPreview } from "./pool/use-item-diff-preview";
import { useState } from "react";

interface EquipCustomItemFormProps {
  readonly buildRevision: number;
  readonly game: Game;
  readonly loaded: boolean;
  readonly listBaseItems: (game: Game) => Promise<readonly BaseItemOption[]>;
  readonly listUniques: (game: Game) => Promise<readonly UniqueItemOption[]>;
  readonly canEdit: boolean;
  readonly onEquip: (slot: string, rawText: string) => Promise<boolean>;
  readonly onAddToPool?: ((rawText: string) => Promise<boolean>) | undefined;
  readonly onEquipped: (slot: string) => void;
  readonly onPreviewEquip: PreviewEquipFn | undefined;
  readonly onRankUniques?: RankUniquesFn | undefined;
}

function resolveSlot(slots: readonly string[], current: string): string {
  if (slots.includes(current)) {
    return current;
  }
  return slots[0] ?? "Weapon 1";
}

function whenEditable<TValue>(canEdit: boolean, value: TValue | undefined): TValue | undefined {
  if (!canEdit) {
    return undefined;
  }
  return value;
}

function pickNotice(slots: readonly string[], defaultSlot: string | null): string | undefined {
  if (defaultSlot !== null && slots.includes(defaultSlot)) {
    return undefined;
  }
  return "This item has no default slot. Choose a slot before you equip it.";
}

interface EquipFormState {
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

function useEquipFormState(
  options: Pick<EquipCustomItemFormProps, "canEdit" | "game" | "onEquip" | "onEquipped">,
): EquipFormState {
  const { canEdit, game, onEquip, onEquipped } = options;
  const slots = slotsForGame(game);
  const [slot, setSlot] = useState(slots[0] ?? "Weapon 1");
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

  async function handleDirectEquip(targetSlot: string, text: string): Promise<boolean> {
    if (!canEdit) {
      return false;
    }
    const ok = await onEquip(targetSlot, text);
    if (ok) {
      onEquipped(targetSlot);
    }
    return ok;
  }

  async function handleSubmit(event: SyntheticEvent): Promise<void> {
    event.preventDefault();
    if (canEdit && rawText.trim() !== "" && (await onEquip(effectiveSlot, rawText))) {
      onEquipped(effectiveSlot);
      setRawText("");
      setNotice(undefined);
    }
  }

  return {
    effectiveSlot,
    handleDirectEquip,
    handlePick,
    handleSlotChange: setSlot,
    handleSubmit,
    notice,
    rawText,
    setRawText,
    slots,
  };
}

/** Panel for pasting raw Path of Exile item text and equipping it into a chosen slot. */
function EquipCustomItemForm({
  buildRevision,
  game,
  loaded,
  listBaseItems,
  listUniques,
  canEdit,
  onEquip,
  onAddToPool,
  onEquipped,
  onPreviewEquip,
  onRankUniques,
}: EquipCustomItemFormProps): JSX.Element {
  const form = useEquipFormState({ canEdit, game, onEquip, onEquipped });
  const [creating, setCreating] = useState(false);
  const bases = useGameList(listBaseItems, game, { enabled: creating, loaded });
  const activePreview = whenEditable(canEdit, onPreviewEquip);
  const activeDirectEquip = whenEditable(canEdit, form.handleDirectEquip);
  const activeAddToPool = whenEditable(canEdit, onAddToPool);
  const formDiff = useItemDiffPreview(activePreview, {
    rawText: form.rawText,
    revision: buildRevision,
    slot: form.effectiveSlot,
  });

  return (
    <form
      className="equip-custom-form"
      onSubmit={(event) => {
        void form.handleSubmit(event);
      }}
    >
      <h2>Paste / Equip Custom Item</h2>
      <div className="form-row">
        <SlotSelect
          slots={form.slots}
          value={form.effectiveSlot}
          disabled={!canEdit}
          onChange={form.handleSlotChange}
        />
        <button type="submit" disabled={!canEdit || form.rawText.trim() === ""}>
          Equip
        </button>
      </div>
      {form.notice !== undefined && (
        <p className="muted" role="status">
          {form.notice}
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
      {creating && (
        <BaseItemPicker
          bases={bases}
          onPick={form.handlePick}
          onDirectEquip={activeDirectEquip}
          onAddToPool={activeAddToPool}
        />
      )}
      <UniqueBrowser
        buildRevision={buildRevision}
        game={game}
        loaded={loaded}
        listUniques={listUniques}
        disabled={!canEdit}
        onPreviewEquip={activePreview}
        onPick={form.handlePick}
        onDirectEquip={activeDirectEquip}
        onAddToPool={activeAddToPool}
        onRankUniques={whenEditable(canEdit, onRankUniques)}
      />
      <label>
        Paste item text
        <textarea
          aria-label="Custom item text"
          rows={5}
          value={form.rawText}
          disabled={!canEdit}
          placeholder="Paste Path of Exile item text..."
          onChange={(event) => {
            form.setRawText(event.target.value);
          }}
        />
      </label>
      {formDiff !== undefined && formDiff.deltas.length > 0 && (
        <ItemDiffBadges deltas={formDiff.deltas} slot={formDiff.slot} />
      )}
    </form>
  );
}

export { EquipCustomItemForm };
