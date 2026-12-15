// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// DOM events are mutable types that the rule rejects.

import type {
  AffixQuery,
  ApplyAffixRequest,
  Game,
  ItemAffixPool,
  ItemCraftPatch,
} from "../../../../../backend/types";
import type { ModifierEntry, ModifierSourceId } from "./add-modifier";
import { CustomModifierField } from "./CustomModifierField";
import type { JSX } from "react";
import { Modal } from "../../../../../header/modals/Modal";
import { ModifierSelect } from "./ModifierSelect";
import { SourceRow } from "./SourceRow";
import { entryTag } from "./add-modifier";
import { useModifierEntries } from "./use-modifier-entries";
import { useState } from "react";

interface AddModifierDialogProps {
  readonly game: Game;
  readonly itemId: number;
  /** Whether the affix drop-downs give the prefixes and suffixes of the item. */
  readonly crafted: boolean;
  readonly disabled: boolean;
  readonly availableItemAffixes: (itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>;
  readonly onApplyAffix: (itemId: number, request: ApplyAffixRequest) => Promise<boolean>;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
  readonly onClose: () => void;
}

/** The modifier of `tierId`, or else the first modifier. */
function selectedEntry(
  entries: readonly ModifierEntry[],
  tierId: string,
): ModifierEntry | undefined {
  const [first] = entries;
  return entries.find((entry) => entry.tier.id === tierId) ?? first;
}

interface AddInput {
  readonly itemId: number;
  readonly isCustom: boolean;
  readonly custom: string;
  readonly selected: ModifierEntry | undefined;
  readonly onApplyAffix: (itemId: number, request: ApplyAffixRequest) => Promise<boolean>;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
  readonly onClose: () => void;
}

/** Adds the custom text or the selected modifier. Returns whether the item changed. */
async function addModifier(input: AddInput): Promise<boolean> {
  const { itemId, isCustom, custom, selected, onApplyAffix, onPatch } = input;
  if (isCustom) {
    return onPatch({ add_mod: { tag: "custom", text: custom.trim() } });
  }
  if (selected === undefined) {
    return false;
  }
  return onApplyAffix(itemId, { affix_id: selected.tier.id, tag: entryTag(selected.group) });
}

/** Adds the modifier, and closes the dialog when the item changed. */
async function addAndClose(input: AddInput): Promise<void> {
  if (await addModifier(input)) {
    input.onClose();
  }
}

/**
 * Upstream "Add Modifier to Item": a source, a sort, and a modifier of the source, or the text of a
 * custom modifier. Add puts the modifier on the item.
 */
function AddModifierDialog(props: AddModifierDialogProps): JSX.Element {
  const { game, itemId, disabled, onApplyAffix, onPatch, onClose } = props;
  const [chosen, setChosen] = useState<ModifierSourceId>();
  const [sortStat, setSortStat] = useState("");
  const [tierId, setTierId] = useState("");
  const [custom, setCustom] = useState("");
  const found = useModifierEntries({ ...props, chosen, sortStat });
  const selected = selectedEntry(found.entries, tierId);
  const isCustom = found.source === "custom";

  const canAdd = (isCustom && custom.trim() !== "") || (!isCustom && selected !== undefined);
  return (
    <Modal title="Add Modifier to Item" onClose={onClose}>
      <SourceRow
        game={game}
        sources={found.sources}
        source={found.source}
        sortStat={sortStat}
        onSource={(next) => {
          setChosen(next);
          setTierId("");
        }}
        onSort={setSortStat}
      />
      {isCustom && <CustomModifierField text={custom} onChange={setCustom} />}
      {!isCustom && (
        <ModifierSelect
          itemId={itemId}
          entries={found.entries}
          selected={selected}
          onSelect={setTierId}
        />
      )}
      {found.error !== "" && (
        <p className="error" role="alert">
          {found.error}
        </p>
      )}
      <div className="modal-actions">
        <button
          type="button"
          disabled={disabled || !canAdd}
          onClick={() => {
            void addAndClose({
              custom,
              isCustom,
              itemId,
              onApplyAffix,
              onClose,
              onPatch,
              selected,
            });
          }}
        >
          Add
        </button>
        <button type="button" onClick={onClose}>
          Cancel
        </button>
      </div>
    </Modal>
  );
}

export { AddModifierDialog };
