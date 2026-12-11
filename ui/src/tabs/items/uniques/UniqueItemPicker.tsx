// Inline handlers are idiomatic React; list caps read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly unique option arrays.

import type { Game, UniqueItemOption } from "../../../backend/types";
import { CardLayout } from "../card/CardLayout";
import type { CharacterLimits } from "./unique-filters";
import { INITIAL_FILTERS } from "./unique-filters";
import type { JSX } from "react";
import { PickerNotice } from "../PickerNotice";
import { UniqueFilterBar } from "./UniqueFilterBar";
import { UniquePickerRow } from "./UniquePickerRow";
import { effectiveUniqueSlot } from "./unique-items";
import { useState } from "react";
import { useTextComparisons } from "../card/computed/use-item-comparisons";
import { useUniqueList } from "./use-unique-list";

const MAX_SHOWN = 100;

interface UniquePickerActions {
  readonly onPick: (rawText: string, slot: string | null) => void;
  readonly onDirectEquip?: ((slot: string, rawText: string) => Promise<boolean>) | undefined;
  readonly onAddToPool?: ((rawText: string) => Promise<boolean>) | undefined;
}

interface UniqueItemPickerProps extends UniquePickerActions {
  readonly game: Game;
  /** The uniques, or the templates of rare items. */
  readonly noun: "Rare" | "Unique";
  readonly list: Parameters<typeof PickerNotice<UniqueItemOption>>[0]["list"];
  readonly character: CharacterLimits;
}

function sortStatus(sorting: boolean, error: string): JSX.Element | undefined {
  if (error !== "") {
    return (
      <p className="error" role="alert">
        {error}
      </p>
    );
  }
  if (!sorting) {
    return undefined;
  }
  return (
    <p className="muted" role="status">
      Sorting...
    </p>
  );
}

/**
 * Item database with the filters and sort stats of PoB, direct Equip / + Pool / Copy actions, and
 * the stat changes of the previewed item.
 */
function UniqueItemPicker({
  game,
  noun,
  list,
  character,
  onPick,
  onDirectEquip,
  onAddToPool,
}: UniqueItemPickerProps): JSX.Element {
  const [filters, setFilters] = useState(INITIAL_FILTERS);
  const [sortStat, setSortStat] = useState("");
  const [preview, setPreview] = useState<UniqueItemOption>();
  const view = useUniqueList({ character, filters, game, items: list.items, sortStat });
  const { rows } = view;
  const diffs = useTextComparisons(preview?.raw, view.slot);
  return (
    <div className="base-item-picker">
      <UniqueFilterBar
        game={game}
        noun={noun}
        filters={filters}
        itemTypes={view.itemTypes}
        leagues={view.leagues}
        sortStat={sortStat}
        onFiltersChange={setFilters}
        onSortStatChange={setSortStat}
      />
      <PickerNotice list={list} noun={`${noun.toLowerCase()} items`} />
      {sortStatus(view.sorting, view.sortError)}
      {list.items.length > 0 && rows.length === 0 && (
        <p className="muted">No {noun.toLowerCase()} items match the filters.</p>
      )}
      <CardLayout raw={preview?.raw} base={preview} diffs={diffs} ranges={noun === "Unique"}>
        <ul className="base-item-list" aria-label={`${noun} items`}>
          {rows.slice(0, MAX_SHOWN).map((row) => {
            const equipSlot = effectiveUniqueSlot(game, filters.targetSlot, row.default_slot);
            return (
              <UniquePickerRow
                key={row.raw}
                row={row}
                change={view.changes.get(row.raw) ?? undefined}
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
          Showing {MAX_SHOWN} of {rows.length} items. Refine the search.
        </p>
      )}
    </div>
  );
}

export { UniqueItemPicker };
export type { UniquePickerActions };
