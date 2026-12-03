// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { filterUniques, uniqueTypesOf } from "./unique-items";
import { useMemo, useState } from "react";
import { CardLayout } from "./card/CardLayout";
import type { GameList } from "../use-game-list";
import type { JSX } from "react";
import { PickerNotice } from "./PickerNotice";
import { PreviewButton } from "./card/PreviewButton";
import { TypeSelect } from "./TypeSelect";
import type { UniqueItemOption } from "../../backend/types";

const MAX_SHOWN = 100;

interface UniqueItemPickerProps {
  readonly uniques: GameList<UniqueItemOption>;
  /** Called with the item text and the default slot of the chosen unique. */
  readonly onPick: (rawText: string, slot: string | null) => void;
}

/** Searchable list of unique items. Choosing one fills in its item text. */
function UniqueItemPicker({ uniques, onPick }: UniqueItemPickerProps): JSX.Element {
  const [query, setQuery] = useState("");
  const [itemType, setItemType] = useState("");
  const [preview, setPreview] = useState<string>();
  const itemTypes = useMemo(() => uniqueTypesOf(uniques.items), [uniques]);
  const matches = useMemo(
    () => filterUniques(uniques.items, query, itemType),
    [uniques, query, itemType],
  );
  return (
    <div className="base-item-picker">
      <div className="form-row">
        <input
          type="search"
          aria-label="Search unique items"
          placeholder="Search name, base, type, or mod..."
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
          }}
        />
        <TypeSelect
          label="Unique item type"
          types={itemTypes}
          value={itemType}
          onChange={setItemType}
        />
      </div>
      <PickerNotice list={uniques} noun="unique items" />
      {uniques.items.length > 0 && matches.length === 0 && (
        <p className="muted">No matching uniques.</p>
      )}
      <CardLayout raw={preview}>
        <ul className="base-item-list" aria-label="Unique items">
          {matches.slice(0, MAX_SHOWN).map((unique) => (
            <li key={unique.raw}>
              <PreviewButton
                label={`${unique.name} (${unique.base_name}, ${unique.item_type})`}
                onPick={() => {
                  onPick(unique.raw, unique.default_slot);
                }}
                onPreview={() => {
                  setPreview(unique.raw);
                }}
              />
            </li>
          ))}
        </ul>
      </CardLayout>
      {matches.length > MAX_SHOWN && (
        <p className="muted">
          Showing {MAX_SHOWN} of {matches.length} uniques. Refine the search.
        </p>
      )}
    </div>
  );
}

export { UniqueItemPicker };
