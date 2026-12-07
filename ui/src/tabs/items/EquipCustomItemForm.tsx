// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BaseItemOption, Game, UniqueItemOption } from "../../backend/types";
import { useMemo, useState } from "react";
import { BaseItemPicker } from "./base-picker/BaseItemPicker";
import { ItemDiffBadges } from "./pool/ItemDiffBadges";
import type { JSX } from "react";
import type { PreviewEquipFn } from "./pool/use-item-diff-preview";
import type { RankUniquesFn } from "./uniques/use-unique-ranking";
import { SlotSelect } from "./SlotSelect";
import { UniqueBrowser } from "./uniques/UniqueBrowser";
import { useEquipFormState } from "./editor-tools/equip-form-state";
import { useGameList } from "../use-game-list";
import { useItemDiffSections } from "./pool/use-item-diff-preview";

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

function whenEditable<TValue>(canEdit: boolean, value: TValue | undefined): TValue | undefined {
  if (!canEdit) {
    return undefined;
  }
  return value;
}

/** Feedback of the clipboard shortcuts and of the last picked item. */
function renderFormStatus(
  clipboardStatus: string | undefined,
  notice: string | undefined,
): JSX.Element {
  return (
    <>
      {clipboardStatus !== undefined && (
        <p className="muted item-clipboard-status" role="status" aria-label="Item clipboard status">
          {clipboardStatus}
        </p>
      )}
      {notice !== undefined && (
        <p className="muted" role="status">
          {notice}
        </p>
      )}
    </>
  );
}

/**
 * Panel for pasting raw Path of Exile item text and equipping it into a chosen slot. Pasting item
 * text anywhere on the Items tab outside a text field fills it in.
 */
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
  const formDiffs = useItemDiffSections(activePreview, {
    rawText: form.rawText,
    revision: buildRevision,
    slots: [form.effectiveSlot],
  });
  const baseDiffPreview = useMemo(
    () => ({ buildRevision, game, onPreviewEquip: activePreview }),
    [activePreview, buildRevision, game],
  );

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
      {renderFormStatus(form.clipboardStatus, form.notice)}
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
          diffPreview={baseDiffPreview}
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
      <ItemDiffBadges diffs={formDiffs} />
    </form>
  );
}

export { EquipCustomItemForm };
