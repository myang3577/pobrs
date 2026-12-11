// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { RARITIES, filterBases, itemTemplate, itemTypesOf } from "./base-items";
import { useMemo, useState } from "react";
import type { BaseItemOption } from "../../../backend/types";
import { CardLayout } from "../card/CardLayout";
import type { GameList } from "../../use-game-list";
import type { JSX } from "react";
import { PickerNotice } from "../PickerNotice";
import { PickerRowActions } from "../card/PickerRowActions";
import type { PickerRowActionsProps } from "../card/PickerRowActions";
import { PreviewButton } from "../card/PreviewButton";
import type { Rarity } from "./base-items";
import { TypeSelect } from "../TypeSelect";
import { useTextComparisons } from "../card/computed/use-item-comparisons";

const MAX_SHOWN = 100;

interface BaseItemPickerProps extends Pick<PickerRowActionsProps, "onAddToPool" | "onDirectEquip"> {
  readonly bases: GameList<BaseItemOption>;
  readonly slots: readonly string[];
  /** Called with the item text and the default slot of the chosen base. */
  readonly onPick: (rawText: string, slot: string | null) => void;
}

function describe(base: BaseItemOption): string {
  const detail = [base.item_type, base.sub_type].filter((part) => part !== null).join(", ");
  return `${base.label} (${detail}, level ${base.req_level})`;
}

/**
 * Searchable list of base items. Choosing one creates the item text of a new item. Hover or
 * focus shows the item card with stat diffs for its matching slots.
 */
function BaseItemPicker({
  bases,
  slots,
  onPick,
  onDirectEquip,
  onAddToPool,
}: BaseItemPickerProps): JSX.Element {
  const [query, setQuery] = useState("");
  const [itemType, setItemType] = useState("");
  const [previewed, setPreviewed] = useState<BaseItemOption>();
  const [rarity, setRarity] = useState<Rarity>("Rare");
  const itemTypes = useMemo(() => itemTypesOf(bases.items), [bases]);
  const matches = useMemo(
    () => filterBases(bases.items, query, itemType),
    [bases, query, itemType],
  );
  const raw = previewed && itemTemplate(previewed, rarity);
  const diffs = useTextComparisons(raw);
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
        <TypeSelect
          label="Base item type"
          types={itemTypes}
          value={itemType}
          onChange={setItemType}
        />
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
      <PickerNotice list={bases} noun="base items" />
      {bases.items.length > 0 && matches.length === 0 && (
        <p className="muted">No matching bases.</p>
      )}
      <CardLayout raw={raw} diffs={diffs} ranges>
        <ul className="base-item-list" aria-label="Base items">
          {matches.slice(0, MAX_SHOWN).map((base) => {
            const template = itemTemplate(base, rarity);
            let equip = onDirectEquip;
            if (base.default_slot === null || !slots.includes(base.default_slot)) {
              equip = undefined;
            }
            return (
              <li key={base.label} className="picker-row">
                <PreviewButton
                  label={describe(base)}
                  copyText={template}
                  onPick={() => {
                    onPick(template, base.default_slot);
                  }}
                  onPreview={() => {
                    setPreviewed(base);
                  }}
                />
                <PickerRowActions
                  itemName={base.label}
                  equipSlot={base.default_slot}
                  rawText={template}
                  onDirectEquip={equip}
                  onAddToPool={onAddToPool}
                />
              </li>
            );
          })}
        </ul>
      </CardLayout>
      {matches.length > MAX_SHOWN && (
        <p className="muted">
          Showing {MAX_SHOWN} of {matches.length} bases. Refine the search.
        </p>
      )}
    </div>
  );
}

export { BaseItemPicker };
