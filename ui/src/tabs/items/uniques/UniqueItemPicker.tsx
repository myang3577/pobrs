// Inline handlers are idiomatic React; list caps and null payloads mirror IPC.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly unique option arrays.

import type { Game, ItemView, UniqueItemOption, UniqueRankEntry } from "../../../backend/types";
import {
  effectiveUniqueSlot,
  filterUniques,
  inferUniqueRankSlot,
  uniqueCompareSlots,
  uniqueTypesOf,
} from "./unique-items";
import { useMemo, useState } from "react";
import { CardLayout } from "../card/CardLayout";
import type { GameList } from "../../use-game-list";
import type { JSX } from "react";
import { PickerNotice } from "../PickerNotice";
import type { PreviewEquipFn } from "../pool/use-item-diff-preview";
import type { RankUniquesFn } from "./use-unique-ranking";
import { UniqueFilterBar } from "./UniqueFilterBar";
import type { UniqueFilterState } from "./UniqueFilterBar";
import { UniquePickerRow } from "./UniquePickerRow";
import type { UniqueRowData } from "./UniquePickerRow";
import { useItemDiffSections } from "../pool/use-item-diff-preview";
import { useUniqueRanking } from "./use-unique-ranking";

const MAX_SHOWN = 100;

interface UniquePickerActions {
  readonly onPreviewEquip: PreviewEquipFn | undefined;
  readonly onPick: (rawText: string, slot: string | null) => void;
  readonly onDirectEquip?: ((slot: string, rawText: string) => Promise<boolean>) | undefined;
  readonly onAddToPool?: ((rawText: string) => Promise<boolean>) | undefined;
  readonly onRankUniques?: RankUniquesFn | undefined;
}

interface UniqueItemPickerProps extends UniquePickerActions {
  readonly buildRevision: number;
  readonly game: Game;
  readonly items?: readonly ItemView[] | undefined;
  readonly useSecondWeaponSet?: boolean | undefined;
  readonly uniques: GameList<UniqueItemOption>;
}

function toRankedRows(entries: readonly UniqueRankEntry[], slot: string): readonly UniqueRowData[] {
  return entries.map((entry) => ({
    base_lines: entry.base_lines,
    base_name: entry.base_name,
    default_slot: slot,
    delta: entry.delta,
    item_type: entry.item_type,
    name: entry.name,
    raw: entry.raw,
    relative_delta: entry.relative_delta,
  }));
}

function displayedRowsOf(
  rankEnabled: boolean,
  ranked: { readonly entries: readonly UniqueRankEntry[]; readonly slot: string } | undefined,
  matches: readonly UniqueItemOption[],
): readonly UniqueRowData[] {
  if (rankEnabled && ranked !== undefined) {
    return toRankedRows(ranked.entries, ranked.slot);
  }
  return matches;
}

const INITIAL_FILTER: UniqueFilterState = {
  itemType: "",
  query: "",
  rankEnabled: false,
  rankStat: "combined_dps",
  targetSlot: "",
};

/**
 * Searchable unique browser with target-slot override, direct Equip / + Pool / Copy actions,
 * multi-slot hover stat-diff preview, and opt-in stat-impact ranking.
 */
function UniqueItemPicker({
  buildRevision,
  game,
  items,
  useSecondWeaponSet = false,
  uniques,
  onPreviewEquip,
  onPick,
  onDirectEquip,
  onAddToPool,
  onRankUniques,
}: UniqueItemPickerProps): JSX.Element {
  const [filter, setFilter] = useState<UniqueFilterState>(INITIAL_FILTER);
  const [preview, setPreview] = useState<UniqueRowData>();
  const itemTypes = useMemo(() => uniqueTypesOf(uniques.items), [uniques]);
  const matches = useMemo(
    () =>
      filterUniques(uniques.items, {
        game,
        itemType: filter.itemType,
        query: filter.query,
        slot: filter.targetSlot,
      }),
    [filter.itemType, filter.query, filter.targetSlot, game, uniques],
  );
  const rankSlot = inferUniqueRankSlot(game, filter.targetSlot, matches);
  const ranking = useUniqueRanking(onRankUniques, {
    buildRevision,
    enabled: filter.rankEnabled,
    itemType: filter.itemType,
    query: filter.query,
    slot: rankSlot,
    stat: filter.rankStat,
  });
  const rows = displayedRowsOf(filter.rankEnabled, ranking.result, matches);
  const diffs = useItemDiffSections(onPreviewEquip, {
    items,
    rawText: preview?.raw,
    revision: buildRevision,
    slots: uniqueCompareSlots(game, { targetSlot: filter.targetSlot, useSecondWeaponSet }, preview),
  });

  return (
    <div className="base-item-picker">
      <UniqueFilterBar
        game={game}
        filter={filter}
        itemTypes={itemTypes}
        rankable={onRankUniques !== undefined}
        hasRankSlot={rankSlot !== undefined}
        rankingLoading={ranking.loading}
        rankingError={ranking.error}
        rankingTruncated={ranking.result?.truncated ?? false}
        rankingEvaluated={ranking.result?.entries.length ?? 0}
        rankingTotalCandidates={ranking.result?.total_candidates ?? 0}
        onFilterChange={setFilter}
      />
      <PickerNotice list={uniques} noun="unique items" />
      {uniques.items.length > 0 && rows.length === 0 && !ranking.loading && (
        <p className="muted">No matching uniques.</p>
      )}
      <CardLayout raw={preview?.raw} base={preview} diffs={diffs}>
        <ul className="base-item-list" aria-label="Unique items">
          {rows.slice(0, MAX_SHOWN).map((row) => {
            const equipSlot = effectiveUniqueSlot(game, filter.targetSlot, row.default_slot);
            return (
              <UniquePickerRow
                key={row.raw}
                row={row}
                equipSlot={equipSlot}
                onPick={() => {
                  onPick(row.raw, equipSlot);
                }}
                onPreview={() => {
                  setPreview(row);
                }}
                onDirectEquip={onDirectEquip}
                onAddToPool={onAddToPool}
              />
            );
          })}
        </ul>
      </CardLayout>
      {rows.length > MAX_SHOWN && (
        <p className="muted">
          Showing {MAX_SHOWN} of {rows.length} uniques. Refine the search.
        </p>
      )}
    </div>
  );
}

export { UniqueItemPicker };
export type { UniquePickerActions };
