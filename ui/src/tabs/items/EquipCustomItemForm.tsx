// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BaseItemOption, Game, ItemView, UniqueItemOption } from "../../backend/types";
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
  readonly items?: readonly ItemView[] | undefined;
  readonly useSecondWeaponSet?: boolean | undefined;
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

interface FormView {
  readonly baseDiffPreview: {
    readonly buildRevision: number;
    readonly game: Game;
    readonly items: readonly ItemView[] | undefined;
    readonly onPreviewEquip: PreviewEquipFn | undefined;
    readonly slots: readonly string[];
    readonly useSecondWeaponSet: boolean;
  };
  readonly bases: ReturnType<typeof useGameList<BaseItemOption>>;
  readonly creating: boolean;
  readonly form: ReturnType<typeof useEquipFormState>;
  readonly formDiffs: ReturnType<typeof useItemDiffSections>;
  readonly handleAddToPool: EquipCustomItemFormProps["onAddToPool"];
  readonly handleDirectEquip: ((slot: string, rawText: string) => Promise<boolean>) | undefined;
  readonly handlePreviewEquip: PreviewEquipFn | undefined;
  readonly handleToggleCreating: () => void;
}

function useCustomFormView(props: EquipCustomItemFormProps): FormView {
  const { buildRevision, canEdit, game, items, listBaseItems, loaded } = props;
  const useSecondWeaponSet = props.useSecondWeaponSet ?? false;
  const form = useEquipFormState({
    canEdit,
    game,
    onEquip: props.onEquip,
    onEquipped: props.onEquipped,
  });
  const [creating, setCreating] = useState(false);
  const bases = useGameList(listBaseItems, game, { enabled: creating, loaded });
  const handlePreviewEquip = whenEditable(canEdit, props.onPreviewEquip);
  const formDiffs = useItemDiffSections(handlePreviewEquip, {
    items,
    rawText: form.rawText,
    revision: buildRevision,
    slots: [form.effectiveSlot],
  });
  const { slots } = form;
  const baseDiffPreview = useMemo(
    () => ({
      buildRevision,
      game,
      items,
      onPreviewEquip: handlePreviewEquip,
      slots,
      useSecondWeaponSet,
    }),
    [buildRevision, game, handlePreviewEquip, items, slots, useSecondWeaponSet],
  );
  return {
    baseDiffPreview,
    bases,
    creating,
    form,
    formDiffs,
    handleAddToPool: whenEditable(canEdit, props.onAddToPool),
    handleDirectEquip: whenEditable(canEdit, form.handleDirectEquip),
    handlePreviewEquip,
    handleToggleCreating: () => {
      setCreating((prev) => !prev);
    },
  };
}

/**
 * Panel for pasting raw Path of Exile item text and equipping it into a chosen slot. Pasting item
 * text anywhere on the Items tab outside a text field fills it in.
 */
function EquipCustomItemForm(props: EquipCustomItemFormProps): JSX.Element {
  const { buildRevision, canEdit, game, items, listUniques, loaded, onRankUniques } = props;
  const view = useCustomFormView(props);

  return (
    <form
      className="equip-custom-form"
      onSubmit={(event) => {
        void view.form.handleSubmit(event);
      }}
    >
      <h2>Paste / Equip Custom Item</h2>
      <div className="form-row">
        <SlotSelect
          slots={view.form.slots}
          value={view.form.effectiveSlot}
          disabled={!canEdit}
          onChange={view.form.handleSlotChange}
        />
        <button type="submit" disabled={!canEdit || view.form.rawText.trim() === ""}>
          Equip
        </button>
      </div>
      {renderFormStatus(view.form.clipboardStatus, view.form.notice)}
      <button
        type="button"
        aria-expanded={view.creating}
        disabled={!canEdit}
        onClick={view.handleToggleCreating}
      >
        Create from Base
      </button>
      {view.creating && (
        <BaseItemPicker
          bases={view.bases}
          diffPreview={view.baseDiffPreview}
          onPick={view.form.handlePick}
          onDirectEquip={view.handleDirectEquip}
          onAddToPool={view.handleAddToPool}
        />
      )}
      <UniqueBrowser
        buildRevision={buildRevision}
        game={game}
        items={items}
        useSecondWeaponSet={props.useSecondWeaponSet ?? false}
        loaded={loaded}
        listUniques={listUniques}
        disabled={!canEdit}
        onPreviewEquip={view.handlePreviewEquip}
        onPick={view.form.handlePick}
        onDirectEquip={view.handleDirectEquip}
        onAddToPool={view.handleAddToPool}
        onRankUniques={whenEditable(canEdit, onRankUniques)}
      />
      <label>
        Paste item text
        <textarea
          aria-label="Custom item text"
          rows={5}
          value={view.form.rawText}
          disabled={!canEdit}
          placeholder="Paste Path of Exile item text..."
          onChange={(event) => {
            view.form.setRawText(event.target.value);
          }}
        />
      </label>
      <ItemDiffBadges diffs={view.formDiffs} />
    </form>
  );
}

export { EquipCustomItemForm };
