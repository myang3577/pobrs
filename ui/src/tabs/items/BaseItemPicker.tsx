// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { RARITIES, filterBases, itemTemplate, itemTypesOf } from "./base-items";
import { gameListNotice, noticeRole } from "../use-game-list";
import { useMemo, useState } from "react";
import type { BaseItemOption } from "../../backend/types";
import type { GameList } from "../use-game-list";
import type { JSX } from "react";
import type { Rarity } from "./base-items";

const MAX_SHOWN = 100;

interface BaseItemPickerProps {
  readonly bases: GameList<BaseItemOption>;
  /** Called with the item text and the default slot of the chosen base. */
  readonly onPick: (rawText: string, slot: string | null) => void;
}

function describe(base: BaseItemOption): string {
  const detail = [base.item_type, base.sub_type].filter((part) => part !== null).join(", ");
  return `${base.name} (${detail}, level ${base.req_level})`;
}

/** Searchable list of base items. Choosing one creates the item text of a new item. */
function BaseItemPicker({ bases, onPick }: BaseItemPickerProps): JSX.Element {
  const [query, setQuery] = useState("");
  const [itemType, setItemType] = useState("");
  const [rarity, setRarity] = useState<Rarity>("Rare");
  const itemTypes = useMemo(() => itemTypesOf(bases.items), [bases]);
  const matches = useMemo(
    () => filterBases(bases.items, query, itemType),
    [bases, query, itemType],
  );
  const notice = gameListNotice(bases, "base items");
  return (
    <div className="base-item-picker">
      <div className="form-row">
        <input
          type="search"
          aria-label="Search base items"
          placeholder="Search base name or type..."
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
          }}
        />
        <select
          aria-label="Base item type"
          value={itemType}
          onChange={(event) => {
            setItemType(event.target.value);
          }}
        >
          <option value="">All types</option>
          {itemTypes.map((entry) => (
            <option key={entry} value={entry}>
              {entry}
            </option>
          ))}
        </select>
        <select
          aria-label="New item rarity"
          value={rarity}
          onChange={(event) => {
            setRarity(RARITIES.find((entry) => entry === event.target.value) ?? "Rare");
          }}
        >
          {RARITIES.map((entry) => (
            <option key={entry} value={entry}>
              {entry}
            </option>
          ))}
        </select>
      </div>
      {notice !== undefined && (
        <p className="muted" role={noticeRole(bases)}>
          {notice}
        </p>
      )}
      {bases.items.length > 0 && matches.length === 0 && (
        <p className="muted">No matching bases.</p>
      )}
      <ul className="base-item-list" aria-label="Base items">
        {matches.slice(0, MAX_SHOWN).map((base) => (
          <li key={base.name}>
            <button
              type="button"
              onClick={() => {
                onPick(itemTemplate(base, rarity), base.default_slot);
              }}
            >
              {describe(base)}
            </button>
          </li>
        ))}
      </ul>
      {matches.length > MAX_SHOWN && (
        <p className="muted">
          Showing {MAX_SHOWN} of {matches.length} bases. Refine the search.
        </p>
      )}
    </div>
  );
}

export { BaseItemPicker };
