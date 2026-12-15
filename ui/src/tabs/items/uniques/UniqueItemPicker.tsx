// Inline handlers are idiomatic React; zero count checks read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly unique option arrays and DOM refs.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, UniqueItemOption } from "../../../backend/types";
import type { JSX, RefObject } from "react";
import { CardLayout } from "../card/CardLayout";
import type { CharacterLimits } from "./unique-filters";
import type { DatabaseKind } from "./UniqueFilterBar";
import { INITIAL_FILTERS } from "./unique-filters";
import { PickerNotice } from "../PickerNotice";
import { UniqueFilterBar } from "./UniqueFilterBar";
import { UniquePickerRow } from "./UniquePickerRow";
import { useEquipmentSlots } from "../slots/equipment-slots";
import { useState } from "react";
import { useTextComparisons } from "../card/computed/use-item-comparisons";
import { useUniqueList } from "./use-unique-list";

const DEFAULT_WEAPON_SET = 1;

interface UniquePickerActions {
  /** Shows the item as the display item (a double-click). */
  readonly onPick: (rawText: string) => void;
  readonly onDirectEquip?: ((slot: string, rawText: string) => Promise<boolean>) | undefined;
  readonly onAddToPool?: ((rawText: string) => Promise<boolean>) | undefined;
}

interface UniqueItemPickerProps extends UniquePickerActions {
  readonly game: Game;
  /** `Unique`, `Rare`, or `Viscera`. */
  readonly noun: DatabaseKind;
  readonly list: Parameters<typeof PickerNotice<UniqueItemOption>>[0]["list"];
  readonly character: CharacterLimits;
  readonly disabled?: boolean | undefined;
  readonly weaponSet?: number | undefined;
  readonly searchInputRef?: RefObject<HTMLInputElement | null> | undefined;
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

function sortStatForKind(noun: DatabaseKind, sortStat: string): string {
  if (noun === "Unique") {
    return sortStat;
  }
  return "";
}

function clearPreviewMatching(
  current: UniqueItemOption | undefined,
  raw: string,
): UniqueItemOption | undefined {
  if (current?.raw === raw) {
    return undefined;
  }
  return current;
}

/**
 * Upstream `ItemDBControl`: filter rows, full scrolling name-only list, hover stat-diff tooltip,
 * double-click to view/edit, Ctrl+click to add & equip (Shift = second slot), and drag-and-drop.
 */
function UniqueItemPicker({
  game,
  noun,
  list,
  character,
  disabled = false,
  weaponSet = DEFAULT_WEAPON_SET,
  searchInputRef,
  onPick,
  onDirectEquip,
  onAddToPool,
}: UniqueItemPickerProps): JSX.Element {
  const [filters, setFilters] = useState(INITIAL_FILTERS);
  const [sortStat, setSortStat] = useState("");
  const [selectedRaw, setSelectedRaw] = useState<string>();
  const [preview, setPreview] = useState<UniqueItemOption>();
  const slots = useEquipmentSlots(game);
  const effectiveSort = sortStatForKind(noun, sortStat);
  const view = useUniqueList({
    character,
    filters,
    game,
    items: list.items,
    sortStat: effectiveSort,
  });
  const { rows } = view;
  // oxlint-disable-next-line unicorn/no-null -- Compare against all compatible slots, as upstream.
  const diffs = useTextComparisons(preview?.raw, null);
  return (
    <div className="base-item-picker">
      <UniqueFilterBar
        game={game}
        noun={noun}
        filters={filters}
        itemTypes={view.itemTypes}
        leagues={view.leagues}
        sortStat={effectiveSort}
        searchInputRef={searchInputRef}
        onFiltersChange={setFilters}
        onSortStatChange={setSortStat}
      />
      <PickerNotice list={list} noun={`${noun.toLowerCase()} items`} />
      {sortStatus(view.sorting, view.sortError)}
      {list.items.length > 0 && rows.length === 0 && (
        <p className="muted">No items found that match those filters.</p>
      )}
      <CardLayout
        raw={preview?.raw}
        base={preview}
        diffs={diffs}
        ranges={noun === "Unique"}
        floating
      >
        <ul className="base-item-list" aria-label={`${noun} items`}>
          {rows.map((row) => (
            <UniquePickerRow
              key={row.raw}
              game={game}
              row={row}
              selected={selectedRaw === row.raw}
              canEdit={!disabled}
              weaponSet={weaponSet}
              slots={slots}
              onSelect={setSelectedRaw}
              onPick={() => {
                onPick(row.raw);
              }}
              onPreview={() => {
                setPreview(row);
              }}
              onPreviewEnd={() => {
                setPreview((current) => clearPreviewMatching(current, row.raw));
              }}
              onDirectEquip={onDirectEquip}
              onAddToPool={onAddToPool}
            />
          ))}
        </ul>
      </CardLayout>
    </div>
  );
}

export { UniqueItemPicker };
export type { UniquePickerActions };
