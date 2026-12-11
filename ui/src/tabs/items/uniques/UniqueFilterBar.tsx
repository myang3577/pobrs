// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry readonly arrays and DOM event handlers.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, ItemRankStat } from "../../../backend/types";
import type { JSX } from "react";
import { TypeSelect } from "../TypeSelect";
import { UniqueRankBar } from "./UniqueRankBar";
import { useEquipmentSlots } from "../doll/slots/equipment-slots";

interface UniqueFilterState {
  readonly query: string;
  readonly itemType: string;
  readonly targetSlot: string;
  readonly rankEnabled: boolean;
  readonly rankStat: ItemRankStat;
}

interface UniqueFilterBarProps {
  readonly game: Game;
  readonly filter: UniqueFilterState;
  readonly itemTypes: readonly string[];
  readonly rankable: boolean;
  readonly hasRankSlot: boolean;
  readonly rankingLoading: boolean;
  readonly rankingError: string;
  readonly rankingTruncated: boolean;
  readonly rankingEvaluated: number;
  readonly rankingTotalCandidates: number;
  readonly onFilterChange: (filter: UniqueFilterState) => void;
}

/** Search input, item type filter, target slot selector, and optional impact ranking bar. */
function UniqueFilterBar({
  game,
  filter,
  itemTypes,
  rankable,
  hasRankSlot,
  rankingLoading,
  rankingError,
  rankingTruncated,
  rankingEvaluated,
  rankingTotalCandidates,
  onFilterChange,
}: UniqueFilterBarProps): JSX.Element {
  const slots = useEquipmentSlots(game);
  return (
    <>
      <div className="form-row">
        <input
          type="search"
          aria-label="Search unique items"
          placeholder="Search name, base, type, or mod..."
          value={filter.query}
          onChange={(event) => {
            onFilterChange({ ...filter, query: event.target.value });
          }}
        />
        <TypeSelect
          label="Unique item type"
          types={itemTypes}
          value={filter.itemType}
          onChange={(itemType) => {
            onFilterChange({ ...filter, itemType });
          }}
        />
        <select
          aria-label="Unique target slot"
          value={filter.targetSlot}
          onChange={(event) => {
            onFilterChange({ ...filter, targetSlot: event.target.value });
          }}
        >
          <option value="">Target slot: Auto</option>
          {slots.map((slot) => (
            <option key={slot} value={slot}>
              {slot}
            </option>
          ))}
          <option value="Jewel">Jewel</option>
        </select>
      </div>
      {rankable && (
        <UniqueRankBar
          enabled={filter.rankEnabled}
          stat={filter.rankStat}
          hasRankSlot={hasRankSlot}
          loading={rankingLoading}
          error={rankingError}
          truncated={rankingTruncated}
          evaluatedCount={rankingEvaluated}
          totalCandidates={rankingTotalCandidates}
          onToggle={(rankEnabled) => {
            onFilterChange({ ...filter, rankEnabled });
          }}
          onStatChange={(rankStat) => {
            onFilterChange({ ...filter, rankStat });
          }}
        />
      )}
    </>
  );
}

export { UniqueFilterBar };
export type { UniqueFilterState };
