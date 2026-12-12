// Inline handlers are idiomatic React; zero count checks read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

import type { AffixSource, AffixType, Game, ItemAffixPool } from "../../../../../backend/types";
import { useMemo, useState } from "react";
import { AffixGroupRow } from "./AffixGroupRow";
import { CardLayout } from "../../../card/CardLayout";
import { FilterSelect } from "../../../uniques/FilterSelect";
import type { JSX } from "react";
import { MOD_SORT_OPTIONS } from "../../../uniques/sort-stats";
import { useAffixPreviews } from "./use-affix-previews";
import { useAffixSort } from "./use-affix-sort";
import { useTextComparisons } from "../../../card/computed/use-item-comparisons";

interface AffixGroupListProps {
  readonly game: Game;
  readonly itemId: number;
  readonly pool: ItemAffixPool;
  readonly rarity: string;
  readonly disabled: boolean;
  readonly onAdd: (tierId: string, source: AffixSource) => void;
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

/** The text of the item with the hovered tier, and its stat changes (upstream affix tooltip). */
function useHoverPreview(
  itemId: number,
  tierId: string | undefined,
): Pick<Parameters<typeof CardLayout>[0], "diffs" | "raw"> {
  const tierIds = useMemo(() => {
    if (tierId === undefined) {
      return [];
    }
    return [tierId];
  }, [tierId]);
  const previews = useAffixPreviews(itemId, tierIds);
  const raw = previews.texts.get(tierId ?? "") ?? undefined;
  const diffs = useTextComparisons(raw, previews.slot);
  return { diffs, raw };
}

/**
 * The affix groups of the pool. "Modifier sorting" orders them by the change of a stat, and hover
 * shows the item with the affix and its stat changes.
 */
function AffixGroupList({
  game,
  itemId,
  pool,
  rarity,
  disabled,
  onAdd,
}: AffixGroupListProps): JSX.Element {
  const [sortStat, setSortStat] = useState("");
  const [hovered, setHovered] = useState<string>();
  const sort = useAffixSort(itemId, pool.groups, sortStat);
  const preview = useHoverPreview(itemId, hovered);
  if (pool.groups.length === 0) {
    return <p className="muted">No matching affixes. Try another source.</p>;
  }
  const activeGroups = new Set(pool.active_groups);
  return (
    <>
      <div className="craft-row">
        <FilterSelect
          label="Modifier sorting"
          options={MOD_SORT_OPTIONS[game]}
          value={sortStat}
          onChange={setSortStat}
        />
      </div>
      {sort.error !== "" && (
        <p className="error" role="alert">
          {sort.error}
        </p>
      )}
      {sort.sorting && (
        <p className="muted" role="status">
          Sorting...
        </p>
      )}
      <CardLayout raw={preview.raw} diffs={preview.diffs}>
        <ul className="affix-group-list" aria-label="Available affixes">
          {sort.groups.map((group) => {
            const isActive = isSlotAffix(group.affix_type) && activeGroups.has(group.group);
            return (
              <AffixGroupRow
                key={`${group.affix_type}:${group.source}:${group.group}`}
                group={group}
                isActive={isActive}
                addDisabled={isActive || isAffixSlotFull(group.affix_type, pool, rarity)}
                disabled={disabled}
                onAdd={onAdd}
                onPreview={setHovered}
                onPreviewEnd={() => {
                  setHovered(undefined);
                }}
              />
            );
          })}
        </ul>
      </CardLayout>
    </>
  );
}

export { AffixGroupList };
