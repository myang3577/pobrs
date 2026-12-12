// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry readonly craft state and async handlers.

import type {
  AffixQuery,
  AffixSource,
  ApplyAffixRequest,
  Game,
  ItemAffixPool,
  ItemCraftState,
} from "../../../../../backend/types";
import { affixCraftLockReason, canFracture, useAffixPool } from "./use-affix-pool";
import { AffixFilterBar } from "./AffixFilterBar";
import { AffixGroupList } from "./AffixGroupList";
import { AffixPoolSummary } from "./AffixPoolSummary";
import type { JSX } from "react";
import { useState } from "react";

interface AffixPickerProps {
  readonly game: Game;
  readonly loaded: boolean;
  readonly buildRevision: number;
  readonly itemId: number;
  readonly craftState: ItemCraftState;
  readonly disabled: boolean;
  readonly open?: boolean | undefined;
  readonly onOpenChange?: ((open: boolean) => void) | undefined;
  readonly availableItemAffixes: (itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>;
  readonly onApplyAffix: (itemId: number, request: ApplyAffixRequest) => Promise<boolean>;
}

function buildApplyRequest(
  tierId: string,
  source: AffixSource,
  fractured: boolean,
): ApplyAffixRequest {
  if (fractured && canFracture(source)) {
    return { affix_id: tierId, tag: "fractured" };
  }
  return { affix_id: tierId };
}

function useOpenToggle(
  controlledOpen: boolean | undefined,
  onOpenChange: ((open: boolean) => void) | undefined,
): readonly [boolean, (open: boolean) => void] {
  const [uncontrolledOpen, setUncontrolledOpen] = useState(false);
  return [controlledOpen ?? uncontrolledOpen, onOpenChange ?? setUncontrolledOpen];
}

/** Modifier picker by crafting source inside `ItemCraftWorkbench`. */
function AffixPicker({
  game,
  loaded,
  buildRevision,
  itemId,
  craftState,
  disabled,
  open: controlledOpen,
  onOpenChange,
  availableItemAffixes,
  onApplyAffix,
}: AffixPickerProps): JSX.Element {
  const [open, setOpen] = useOpenToggle(controlledOpen, onOpenChange);
  const [fractured, setFractured] = useState(false);
  const lockReason = affixCraftLockReason(craftState, loaded);
  const poolState = useAffixPool({
    availableItemAffixes,
    buildRevision,
    enabled: open && lockReason === undefined,
    itemId,
  });

  async function handleAdd(tierId: string, source: AffixSource): Promise<void> {
    if (await onApplyAffix(itemId, buildApplyRequest(tierId, source, fractured))) {
      poolState.refresh();
    }
  }

  if (lockReason !== undefined) {
    return (
      <div className="craft-subsection" aria-label="Affix pool crafter">
        <p className="muted item-control-hint" role="status">
          {lockReason}
        </p>
      </div>
    );
  }

  return (
    <div className="craft-subsection" aria-label="Affix pool crafter">
      <div className="craft-row">
        <button
          type="button"
          aria-expanded={open}
          disabled={disabled}
          onClick={() => {
            setOpen(!open);
          }}
        >
          Add Affix
        </button>
      </div>
      {open && (
        <div className="affix-picker-body">
          <AffixPoolSummary loading={poolState.loading} pool={poolState.pool} />
          <AffixFilterBar
            affixType={poolState.affixType}
            availableSources={poolState.availableSources}
            disabled={disabled}
            fractured={fractured}
            search={poolState.search}
            source={poolState.source}
            onAffixTypeChange={poolState.handleAffixTypeChange}
            onFracturedChange={setFractured}
            onSearchChange={poolState.handleSearchChange}
            onSourceChange={poolState.handleSourceChange}
          />
          {poolState.error !== "" && (
            <p className="error" role="alert">
              {poolState.error}
            </p>
          )}
          {poolState.pool !== undefined && (
            <AffixGroupList
              game={game}
              itemId={itemId}
              pool={poolState.pool}
              rarity={craftState.rarity}
              disabled={disabled}
              onAdd={(tierId, source) => {
                void handleAdd(tierId, source);
              }}
            />
          )}
        </div>
      )}
    </div>
  );
}

export { AffixPicker };
export type { AvailableAffixesFn } from "./use-affix-pool";
