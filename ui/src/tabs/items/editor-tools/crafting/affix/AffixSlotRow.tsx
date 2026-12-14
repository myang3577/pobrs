// Inline handlers are idiomatic React; the slider steps read clearer as literals.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// DOM events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The backend has null for an empty slot.
/* oxlint-disable unicorn/no-null */

import type { AffixGroupOption, AffixSlotPatch, ItemAffixSlot } from "../../../../../backend/types";
import {
  groupKey,
  groupLabel,
  groupOfTier,
  hasRoll,
  rollPosition,
  tierAtRoll,
} from "./affix-slots";
import type { JSX } from "react";
import { useState } from "react";

const STEPS = 1000;
const DEFAULT_POSITION = 0.5;
const NONE = "";
const LABELS: Readonly<Record<ItemAffixSlot["affix_type"], string>> = {
  prefix: "Prefix",
  suffix: "Suffix",
};

interface AffixSlotRowProps {
  readonly index: number;
  /** The number of the slot among the slots of its type, from 1. */
  readonly number: number;
  readonly slot: ItemAffixSlot;
  /** The groups of the slot type, in the order of the modifier sorting. */
  readonly groups: readonly AffixGroupOption[];
  /** The groups that other slots have. */
  readonly taken: ReadonlySet<string>;
  readonly disabled: boolean;
  readonly onSet: (patch: AffixSlotPatch) => void;
}

/** The group of the affix in the slot. */
function slotGroup(
  slot: ItemAffixSlot,
  groups: readonly AffixGroupOption[],
): AffixGroupOption | undefined {
  if (slot.affix_id === null) {
    return undefined;
  }
  return groupOfTier(groups, slot.affix_id);
}

/** The slider position of the slot, from 0 to `STEPS`. */
function positionOf(slot: ItemAffixSlot, group: AffixGroupOption | undefined): number {
  if (group === undefined || slot.affix_id === null) {
    return DEFAULT_POSITION * STEPS;
  }
  return Math.round(rollPosition(group, slot.affix_id, slot.range) * STEPS);
}

function selectedKey(group: AffixGroupOption | undefined): string {
  if (group === undefined) {
    return NONE;
  }
  return groupKey(group);
}

/** The slot with the affix of `group` at slider position `position`, or empty. */
function slotPatch(
  index: number,
  group: AffixGroupOption | undefined,
  position: number,
): AffixSlotPatch {
  if (group === undefined) {
    return { affix_id: null, range: DEFAULT_POSITION, slot: index };
  }
  const { range, tierId } = tierAtRoll(group, position / STEPS);
  return { affix_id: tierId, range, slot: index };
}

/** The draft position of the "Roll:" slider, which follows the saved roll. */
function useRollDraft(committed: number): readonly [number, (position: number) => void] {
  const [draft, setDraft] = useState(committed);
  const [tracked, setTracked] = useState(committed);
  if (tracked !== committed) {
    setTracked(committed);
    setDraft(committed);
  }
  return [draft, setDraft];
}

/**
 * One "Prefix:" or "Suffix:" drop-down of a crafted item, with its "Roll:" slider (upstream
 * `displayItemAffix` and `displayItemAffixRange`).
 */
function AffixSlotRow({
  index,
  number,
  slot,
  groups,
  taken,
  disabled,
  onSet,
}: AffixSlotRowProps): JSX.Element {
  const current = slotGroup(slot, groups);
  const committed = positionOf(slot, current);
  const [draft, setDraft] = useRollDraft(committed);
  const label = LABELS[slot.affix_type];
  const options = groups.filter((group) => group === current || !taken.has(groupKey(group)));

  function commitRoll(): void {
    if (current !== undefined && draft !== committed) {
      onSet(slotPatch(index, current, draft));
    }
  }

  return (
    <div className="affix-slot">
      <label className="item-control-row">
        <span>{label}:</span>
        <select
          aria-label={`${label} ${String(number)}`}
          value={selectedKey(current)}
          disabled={disabled}
          onChange={(event) => {
            const group = options.find((entry) => groupKey(entry) === event.target.value);
            onSet(slotPatch(index, group, draft));
          }}
        >
          <option value={NONE}>None</option>
          {options.map((group) => (
            <option key={groupKey(group)} value={groupKey(group)}>
              {groupLabel(group)}
            </option>
          ))}
        </select>
      </label>
      {current !== undefined && hasRoll(current) && (
        <label className="item-control-row">
          <span>Roll:</span>
          <input
            type="range"
            aria-label={`${label} ${String(number)} roll`}
            min={0}
            max={STEPS}
            step={1}
            value={draft}
            disabled={disabled}
            onChange={(event) => {
              setDraft(Number(event.target.value));
            }}
            onPointerUp={commitRoll}
            onKeyUp={commitRoll}
            onBlur={commitRoll}
          />
        </label>
      )}
    </div>
  );
}

export { AffixSlotRow };
