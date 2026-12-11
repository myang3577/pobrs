// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BaseItemOption, Game, ItemView } from "../../../backend/types";
import { RARITIES, baseCompareSlots, filterBases, itemTemplate, itemTypesOf } from "./base-items";
import { useMemo, useState } from "react";
import { CardLayout } from "../card/CardLayout";
import type { GameList } from "../../use-game-list";
import type { JSX } from "react";
import { PickerNotice } from "../PickerNotice";
import { PickerRowActions } from "../card/PickerRowActions";
import type { PickerRowActionsProps } from "../card/PickerRowActions";
import { PreviewButton } from "../card/PreviewButton";
import type { PreviewEquipFn } from "../pool/use-item-diff-preview";
import type { Rarity } from "./base-items";
import { TypeSelect } from "../TypeSelect";
import { useItemDiffSections } from "../pool/use-item-diff-preview";

const MAX_SHOWN = 100;
const NO_REVISION = 0;

interface BaseItemPickerProps extends Pick<PickerRowActionsProps, "onAddToPool" | "onDirectEquip"> {
  readonly bases: GameList<BaseItemOption>;
  /** Stat diff previews of the hovered base. Without it, the card shows no diffs. */
  readonly diffPreview?: BaseDiffPreview | undefined;
  /** Called with the item text and the default slot of the chosen base. */
  readonly onPick: (rawText: string, slot: string | null) => void;
}

function describe(base: BaseItemOption): string {
  const detail = [base.item_type, base.sub_type].filter((part) => part !== null).join(", ");
  return `${base.label} (${detail}, level ${base.req_level})`;
}

interface BaseDiffPreview {
  readonly buildRevision: number;
  readonly game: Game;
  readonly items?: readonly ItemView[] | undefined;
  readonly onPreviewEquip: PreviewEquipFn | undefined;
  /** Slots that the build can use. */
  readonly slots: readonly string[];
  readonly useSecondWeaponSet?: boolean | undefined;
}

/** Item text and multi-slot stat diffs of the previewed base. */
function useBasePreview(
  previewed: BaseItemOption | undefined,
  rarity: Rarity,
  diffPreview: BaseDiffPreview | undefined,
): {
  readonly raw: string | undefined;
  readonly diffs: ReturnType<typeof useItemDiffSections>;
} {
  const raw = previewed && itemTemplate(previewed, rarity);
  let slots: readonly string[] = [];
  if (previewed !== undefined && diffPreview !== undefined) {
    slots = baseCompareSlots(
      {
        game: diffPreview.game,
        slots: diffPreview.slots,
        useSecondWeaponSet: diffPreview.useSecondWeaponSet ?? false,
      },
      previewed,
    );
  }
  const diffs = useItemDiffSections(diffPreview?.onPreviewEquip, {
    items: diffPreview?.items,
    rawText: raw,
    revision: diffPreview?.buildRevision ?? NO_REVISION,
    slots,
  });
  return { diffs, raw };
}

/**
 * Searchable list of base items. Choosing one creates the item text of a new item. Hover or
 * focus shows the item card with stat diffs for its matching slots.
 */
function BaseItemPicker({
  bases,
  diffPreview,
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
  const preview = useBasePreview(previewed, rarity, diffPreview);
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
      <CardLayout raw={preview.raw} diffs={preview.diffs} ranges>
        <ul className="base-item-list" aria-label="Base items">
          {matches.slice(0, MAX_SHOWN).map((base) => {
            const template = itemTemplate(base, rarity);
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
                  onDirectEquip={onDirectEquip}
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
