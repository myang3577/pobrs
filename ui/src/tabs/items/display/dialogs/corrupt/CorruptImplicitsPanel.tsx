// Inline handlers are idiomatic React; DOM events are mutable browser objects.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  CorruptModOption,
  CorruptSourceOptions,
  Game,
  ItemAffixPreviews,
} from "../../../../../backend/types";
import { previewScore, sortByPreviewScore, useModPreviewRanking } from "../mod-dialog-hooks";
import { useContext, useMemo, useState } from "react";
import { CorruptSlotRow } from "./CorruptSlotRow";
import { FilterSelect } from "../../../uniques/FilterSelect";
import { ItemCards } from "../../../card/computed/item-cards";
import type { JSX } from "react";
import { MOD_SORT_OPTIONS } from "../../../uniques/sort-stats";

const EMPTY_MODS: readonly CorruptModOption[] = [];
const MIN_SOURCES_TO_SWITCH = 1;
const SCOURGE_UPSIDE_SLOTS = 2;

interface CorruptImplicitsPanelProps {
  readonly game: Game;
  readonly itemId: number;
  readonly sources: readonly CorruptSourceOptions[];
  readonly activeSource: CorruptSourceOptions | undefined;
  readonly selections: readonly string[];
  readonly onSelectSource: (source: string) => void;
  readonly onSelectSlot: (slotIndex: number, affixId: string) => void;
}

function useSortedCorruptPools(
  itemId: number,
  activeSource: CorruptSourceOptions | undefined,
  sortStat: string,
): {
  readonly error: string;
  readonly primary: readonly CorruptModOption[];
  readonly downside: readonly CorruptModOption[];
} {
  const ctx = useContext(ItemCards);
  const allModIds = useMemo(() => {
    if (sortStat === "" || activeSource === undefined) {
      return [];
    }
    return [
      ...activeSource.mods.map((mod) => mod.id),
      ...activeSource.downside_mods.map((mod) => mod.id),
    ];
  }, [activeSource, sortStat]);
  const sourceName = activeSource?.source ?? "";
  const query = ctx?.corruptModPreviews;
  const fetchPreviews = useMemo(
    () => async (): Promise<ItemAffixPreviews | undefined> =>
      query?.(itemId, sourceName, allModIds),
    [allModIds, itemId, query, sourceName],
  );
  const { previews, changes, error } = useModPreviewRanking({
    cacheKey: JSON.stringify([ctx?.revision, itemId, sourceName, allModIds]),
    fetchPreviews,
    keys: allModIds,
    sortStat,
  });
  const primary = useMemo(
    () =>
      sortByPreviewScore({
        items: activeSource?.mods ?? EMPTY_MODS,
        scoreOf: (mod) => previewScore(mod.id, previews, changes),
        sortStat,
      }),
    [activeSource?.mods, changes, previews, sortStat],
  );
  const downside = useMemo(
    () =>
      sortByPreviewScore({
        items: activeSource?.downside_mods ?? EMPTY_MODS,
        scoreOf: (mod) => previewScore(mod.id, previews, changes),
        sortStat,
      }),
    [activeSource?.downside_mods, changes, previews, sortStat],
  );
  return { downside, error, primary };
}

/**
 * Implicits (`PoE` 1) / Enchants (`PoE` 2) panel of the Corrupt dialog:
 * Source, Sort by, and Implicit #1..5 / Enchant #1..8 drop-downs with group exclusion.
 */
function CorruptImplicitsPanel({
  game,
  itemId,
  sources,
  activeSource,
  selections,
  onSelectSource,
  onSelectSlot,
}: CorruptImplicitsPanelProps): JSX.Element {
  const [sortStat, setSortStat] = useState("");
  const { primary, downside, error } = useSortedCorruptPools(itemId, activeSource, sortStat);
  return (
    <>
      <div className="craft-row">
        <label className="item-control-row">
          <span>Source:</span>
          <select
            value={activeSource?.source ?? ""}
            disabled={sources.length <= MIN_SOURCES_TO_SWITCH}
            onChange={(event) => {
              onSelectSource(event.target.value);
            }}
          >
            {sources.map((entry) => (
              <option key={entry.source} value={entry.source}>
                {entry.source}
              </option>
            ))}
          </select>
        </label>
        <div className="item-control-row">
          <span>Sort by:</span>
          <FilterSelect
            label="Sort by"
            options={MOD_SORT_OPTIONS[game]}
            value={sortStat}
            onChange={setSortStat}
          />
        </div>
      </div>
      {activeSource?.implicits_locked === true && (
        <p className="muted">This Items Implicits Cannot Be Changed</p>
      )}
      {activeSource !== undefined &&
        !activeSource.implicits_locked &&
        Array.from({ length: activeSource.slot_count }, (_unused, slotIndex) => {
          let pool = primary;
          if (activeSource.source === "Scourge" && slotIndex >= SCOURGE_UPSIDE_SLOTS) {
            pool = downside;
          }
          return (
            <CorruptSlotRow
              key={slotIndex}
              game={game}
              source={activeSource}
              slotIndex={slotIndex}
              mods={pool}
              selections={selections}
              onSelectSlot={onSelectSlot}
            />
          );
        })}
      {error !== "" && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}

export { CorruptImplicitsPanel };
