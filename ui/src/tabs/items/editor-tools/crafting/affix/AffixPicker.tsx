// Inline handlers are idiomatic React; zero count checks read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly craft state and async handlers.

import type {
  AffixQuery,
  AffixSource,
  AffixType,
  ApplyAffixRequest,
  ItemAffixPool,
  ItemCraftState,
} from "../../../../../backend/types";
import { affixCraftLockReason, canFracture, useAffixPool } from "./use-affix-pool";
import { AffixFilterBar } from "./AffixFilterBar";
import { AffixGroupRow } from "./AffixGroupRow";
import { AffixPoolSummary } from "./AffixPoolSummary";
import type { JSX } from "react";
import { useState } from "react";

interface AffixPickerProps {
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

function isSlotAffix(affixType: AffixType): boolean {
  return affixType === "prefix" || affixType === "suffix";
}

function isAffixSlotFull(affixType: AffixType, pool: ItemAffixPool, rarity: string): boolean {
  if (rarity.toUpperCase() === "NORMAL") {
    return false;
  }
  if (affixType === "prefix") {
    return pool.prefix_count >= pool.max_prefixes;
  }
  if (affixType === "suffix") {
    return pool.suffix_count >= pool.max_suffixes;
  }
  return false;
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

function renderAffixGroupList(input: {
  readonly disabled: boolean;
  readonly onAdd: (tierId: string, source: AffixSource) => void;
  readonly pool: ItemAffixPool;
  readonly rarity: string;
}): JSX.Element {
  const { disabled, onAdd, pool, rarity } = input;
  if (pool.groups.length === 0) {
    return <p className="muted">No matching affixes. Try another source.</p>;
  }
  const activeGroups = new Set(pool.active_groups);
  return (
    <ul className="affix-group-list" aria-label="Available affixes">
      {pool.groups.map((group) => {
        const isActive = isSlotAffix(group.affix_type) && activeGroups.has(group.group);
        return (
          <AffixGroupRow
            key={`${group.affix_type}:${group.source}:${group.group}`}
            group={group}
            isActive={isActive}
            addDisabled={isActive || isAffixSlotFull(group.affix_type, pool, rarity)}
            disabled={disabled}
            onAdd={onAdd}
          />
        );
      })}
    </ul>
  );
}

/** Modifier picker by crafting source inside `ItemCraftWorkbench`. */
function AffixPicker({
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
          {poolState.pool !== undefined &&
            renderAffixGroupList({
              disabled,
              onAdd: (tierId, source) => {
                void handleAdd(tierId, source);
              },
              pool: poolState.pool,
              rarity: craftState.rarity,
            })}
        </div>
      )}
    </div>
  );
}

export { AffixPicker };
export type { AvailableAffixesFn } from "./use-affix-pool";
