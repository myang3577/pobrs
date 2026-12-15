// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type {
  AffixQuery,
  ApplyAffixRequest,
  Game,
  ItemAffixPool,
  ItemCraftPatch,
  ItemCraftState,
} from "../../../../../backend/types";
import { AddModifierDialog } from "./AddModifierDialog";
import { CruciblePicker } from "../crucible/CruciblePicker";
import { CustomModifierList } from "./CustomModifierList";
import type { JSX } from "react";
import { useState } from "react";

interface CustomModifierSectionProps {
  readonly game: Game;
  readonly loaded: boolean;
  readonly itemId: number;
  readonly craftState: ItemCraftState;
  /** Whether the affix drop-downs give the prefixes and suffixes of the item. */
  readonly crafted: boolean;
  readonly disabled: boolean;
  readonly availableItemAffixes:
    | ((itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>)
    | undefined;
  readonly onApplyAffix: (itemId: number, request: ApplyAffixRequest) => Promise<boolean>;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

/** Upstream shows "Add modifier..." and the custom modifiers for magic and rare items. */
function takesModifiers(craftState: ItemCraftState): boolean {
  return craftState.rarity === "MAGIC" || craftState.rarity === "RARE";
}

/**
 * The custom modifier section of upstream `ItemsTab`: "Add modifier...", "Add Crucible mod..."
 * right of it, and the crafted, Crucible, and custom modifiers.
 */
function CustomModifierSection({
  game,
  loaded,
  itemId,
  craftState,
  crafted,
  disabled,
  availableItemAffixes,
  onApplyAffix,
  onPatch,
}: CustomModifierSectionProps): JSX.Element {
  const [adding, setAdding] = useState(false);
  const addable = takesModifiers(craftState);
  const listed = addable || craftState.mods.some((mod) => mod.tag === "crucible");
  return (
    <div className="craft-subsection" role="group" aria-label="Custom modifier controls">
      <div className="craft-row">
        {addable && (
          <button
            type="button"
            disabled={disabled || !loaded || availableItemAffixes === undefined}
            onClick={() => {
              setAdding(true);
            }}
          >
            Add modifier...
          </button>
        )}
        {loaded && game === "poe1" && (
          <CruciblePicker itemId={itemId} disabled={disabled} onPatch={onPatch} />
        )}
      </div>
      {listed && (
        <CustomModifierList mods={craftState.mods} disabled={disabled} onPatch={onPatch} />
      )}
      {adding && availableItemAffixes !== undefined && (
        <AddModifierDialog
          game={game}
          itemId={itemId}
          crafted={crafted}
          disabled={disabled}
          availableItemAffixes={availableItemAffixes}
          onApplyAffix={onApplyAffix}
          onPatch={onPatch}
          onClose={() => {
            setAdding(false);
          }}
        />
      )}
    </div>
  );
}

export { CustomModifierSection };
