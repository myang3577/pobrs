import type { BaseItemOption, Game, ItemView } from "../../../backend/types";
import type { PreviewEquipFn } from "../pool/use-item-diff-preview";
import { useEquipFormState } from "./equip-form-state";
import { useGameList } from "../../use-game-list";
import { useItemDiffSections } from "../pool/use-item-diff-preview";
import { useState } from "react";

/** What the paste form edits and the edits that it makes. */
interface CustomFormOptions {
  readonly buildRevision: number;
  readonly game: Game;
  readonly items?: readonly ItemView[] | undefined;
  readonly loaded: boolean;
  readonly listBaseItems: (game: Game) => Promise<readonly BaseItemOption[]>;
  readonly canEdit: boolean;
  readonly onEquip: (slot: string, rawText: string) => Promise<boolean>;
  readonly onAddToPool?: ((rawText: string) => Promise<boolean>) | undefined;
  readonly onEquipped: (slot: string) => void;
  /** Item text with what it takes from the equipped item of its slot. */
  readonly onMigrate: (rawText: string) => Promise<string>;
  readonly onPreviewEquip: PreviewEquipFn | undefined;
}

function whenEditable<TValue>(canEdit: boolean, value: TValue | undefined): TValue | undefined {
  if (!canEdit) {
    return undefined;
  }
  return value;
}

/** The state of the paste form of the Items tab. */
interface FormView {
  readonly bases: ReturnType<typeof useGameList<BaseItemOption>>;
  readonly creating: boolean;
  readonly form: ReturnType<typeof useEquipFormState>;
  readonly formDiffs: ReturnType<typeof useItemDiffSections>;
  readonly handleAddToPool: CustomFormOptions["onAddToPool"];
  readonly handleDirectEquip: ((slot: string, rawText: string) => Promise<boolean>) | undefined;
  readonly handleToggleCreating: () => void;
}

/** The state of the paste form: the pasted text, its slot, its stat changes, and the base list. */
function useCustomFormView(props: CustomFormOptions): FormView {
  const { buildRevision, canEdit, game, items, listBaseItems, loaded } = props;
  const form = useEquipFormState({
    canEdit,
    game,
    onEquip: props.onEquip,
    onEquipped: props.onEquipped,
    onMigrate: props.onMigrate,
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
  return {
    bases,
    creating,
    form,
    formDiffs,
    handleAddToPool: whenEditable(canEdit, props.onAddToPool),
    handleDirectEquip: whenEditable(canEdit, form.handleDirectEquip),
    handleToggleCreating: () => {
      setCreating((prev) => !prev);
    },
  };
}

export { useCustomFormView };
export type { FormView };
