// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { filterUniques, uniqueTypesOf } from "./unique-items";
import { useMemo, useState } from "react";
import { CardLayout } from "../card/CardLayout";
import type { GameList } from "../../use-game-list";
import type { JSX } from "react";
import { PickerNotice } from "../PickerNotice";
import { PreviewButton } from "../card/PreviewButton";
import type { PreviewEquipFn } from "../pool/use-item-diff-preview";
import { TypeSelect } from "../TypeSelect";
import type { UniqueItemOption } from "../../../backend/types";
import { useItemDiffPreview } from "../pool/use-item-diff-preview";

const MAX_SHOWN = 100;

interface UniqueItemPickerProps {
  readonly buildRevision: number;
  readonly uniques: GameList<UniqueItemOption>;
  /** Non-mutating stat-diff preview handler for hovering or focusing a unique. */
  readonly onPreviewEquip: PreviewEquipFn | undefined;
  /** Called with the item text and the default slot of the chosen unique. */
  readonly onPick: (rawText: string, slot: string | null) => void;
}

/**
 * Searchable list of unique items. Choosing one fills in its item text; hover previews stat diff
 * for uniques that have a default equipment slot.
 */
function UniqueItemPicker({
  buildRevision,
  uniques,
  onPreviewEquip,
  onPick,
}: UniqueItemPickerProps): JSX.Element {
  const [query, setQuery] = useState("");
  const [itemType, setItemType] = useState("");
  const [preview, setPreview] = useState<UniqueItemOption>();
  const itemTypes = useMemo(() => uniqueTypesOf(uniques.items), [uniques]);
  const matches = useMemo(
    () => filterUniques(uniques.items, query, itemType),
    [uniques, query, itemType],
  );
  const previewSlot = preview?.default_slot ?? undefined;
  const diff = useItemDiffPreview(onPreviewEquip, {
    rawText: preview?.raw,
    revision: buildRevision,
    slot: previewSlot,
  });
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
      <CardLayout raw={preview?.raw} deltas={diff?.deltas} diffSlot={diff?.slot}>
        <ul className="base-item-list" aria-label="Unique items">
          {matches.slice(0, MAX_SHOWN).map((unique) => (
            <li key={unique.raw}>
              <PreviewButton
                label={`${unique.name} (${unique.base_name}, ${unique.item_type})`}
                onPick={() => {
                  onPick(unique.raw, unique.default_slot);
                }}
                onPreview={() => {
                  setPreview(unique);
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
