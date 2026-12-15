// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type {
  AffixGroupOption,
  AffixQuery,
  AffixSlotPatch,
  Game,
  ItemAffixPool,
  ItemAffixSlot,
  ItemCraftState,
} from "../../../../../backend/types";
import { groupKey, groupOfTier, slotGroups } from "./affix-slots";
import { useMemo, useState } from "react";
import { AffixSlotRow } from "./AffixSlotRow";
import { FilterSelect } from "../../../uniques/FilterSelect";
import type { JSX } from "react";
import { MOD_SORT_OPTIONS } from "../../../uniques/sort-stats";
import { useAffixGroups } from "./use-affix-groups";
import { useAffixSort } from "./use-affix-sort";

type AvailableAffixes = (itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>;

const QUERIES: Readonly<Record<ItemAffixSlot["affix_type"], AffixQuery>> = {
  prefix: { affix_type: "prefix" },
  suffix: { affix_type: "suffix" },
};

interface AffixSlotControlsProps {
  readonly game: Game;
  readonly itemId: number;
  readonly buildRevision: number;
  readonly craftState: ItemCraftState;
  readonly disabled: boolean;
  readonly availableItemAffixes: AvailableAffixes;
  readonly onSetAffixSlot: (itemId: number, patch: AffixSlotPatch) => Promise<boolean>;
}

interface SlotGroupsInput {
  readonly itemId: number;
  readonly affixType: ItemAffixSlot["affix_type"];
  readonly revision: number;
  readonly sortStat: string;
  readonly availableItemAffixes: AvailableAffixes;
}

/** The groups of the slots of one type, sorted by `sortStat`, and the error of their pool. */
function useSlotGroups(input: SlotGroupsInput): {
  readonly groups: readonly AffixGroupOption[];
  readonly sorted: readonly AffixGroupOption[];
  readonly error: string;
} {
  const { itemId, affixType, revision, sortStat, availableItemAffixes } = input;
  const pool = useAffixGroups({
    availableItemAffixes,
    itemId,
    query: QUERIES[affixType],
    revision,
  });
  const groups = useMemo(
    () => slotGroups(pool.last?.groups ?? [], affixType),
    [affixType, pool.last],
  );
  const sorted = useAffixSort(itemId, groups, sortStat).groups;
  return { error: pool.error, groups, sorted };
}

/** The group key of the affix of each slot. */
function slotKeys(
  slots: readonly ItemAffixSlot[],
  groups: readonly AffixGroupOption[],
): readonly (string | undefined)[] {
  return slots.map((slot) => {
    const group = groupOfTier(groups, slot.affix_id ?? "");
    return group && groupKey(group);
  });
}

/** The group keys of the slots other than `index`. */
function takenKeys(keys: readonly (string | undefined)[], index: number): ReadonlySet<string> {
  return new Set(keys.filter((_key, other) => other !== index).flatMap((key) => key ?? []));
}

/** The number of `slots[index]` among the slots of its type, from 1. */
function slotNumber(slots: readonly ItemAffixSlot[], index: number): number {
  const affixType = slots[index]?.affix_type;
  return slots.filter((slot, other) => other <= index && slot.affix_type === affixType).length;
}

/**
 * "Modifier sorting:" and the affix drop-downs of a crafted item (upstream `craftingSorting` and
 * `displayItemAffix`). Cluster jewels have no sorting, as upstream.
 */
function AffixSlotControls({
  game,
  itemId,
  buildRevision,
  craftState,
  disabled,
  availableItemAffixes,
  onSetAffixSlot,
}: AffixSlotControlsProps): JSX.Element {
  const [sortStat, setSortStat] = useState("");
  const input = { availableItemAffixes, itemId, revision: buildRevision, sortStat };
  const byType = {
    prefix: useSlotGroups({ ...input, affixType: "prefix" }),
    suffix: useSlotGroups({ ...input, affixType: "suffix" }),
  };
  const slots = craftState.affix_slots;
  const keys = slotKeys(slots, [...byType.prefix.groups, ...byType.suffix.groups]);
  const error = byType.prefix.error || byType.suffix.error;
  return (
    <div className="craft-subsection" role="group" aria-label="Affix slots">
      {craftState.cluster === null && (
        <div className="item-control-row">
          <span>Modifier sorting:</span>
          <FilterSelect
            label="Modifier sorting"
            options={MOD_SORT_OPTIONS[game]}
            value={sortStat}
            onChange={setSortStat}
          />
        </div>
      )}
      {slots.map((slot, index) => (
        <AffixSlotRow
          key={`${slot.affix_type}-${String(slotNumber(slots, index))}`}
          index={index}
          number={slotNumber(slots, index)}
          slot={slot}
          groups={byType[slot.affix_type].sorted}
          taken={takenKeys(keys, index)}
          disabled={disabled}
          onSet={(patch) => {
            void onSetAffixSlot(itemId, patch);
          }}
        />
      ))}
      {error !== "" && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}

export { AffixSlotControls };
