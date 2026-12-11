// Inline handlers are idiomatic React; result slices read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly base item arrays.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BaseItemOption, Game, ItemCraftPatch } from "../../../../backend/types";
import { baseSwapPatch, filterBases } from "../../base-picker/base-items";
import { useMemo, useState } from "react";
import type { JSX } from "react";
import { PickerNotice } from "../../PickerNotice";
import { useGameList } from "../../../use-game-list";

const MAX_BASE_RESULTS = 25;

interface BaseSwapPickerProps {
  readonly game: Game;
  readonly loaded: boolean;
  readonly currentBase: string;
  readonly disabled: boolean;
  readonly listBaseItems: (game: Game) => Promise<readonly BaseItemOption[]>;
  /** Called with the crafting update that swaps the item to the chosen base. */
  readonly onSelectBase: (patch: ItemCraftPatch) => Promise<boolean>;
}

/** Searchable base-type swap picker backed by `listBaseItems`. */
function BaseSwapPicker({
  game,
  loaded,
  currentBase,
  disabled,
  listBaseItems,
  onSelectBase,
}: BaseSwapPickerProps): JSX.Element {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const bases = useGameList(listBaseItems, game, { enabled: open, loaded });
  const matches = useMemo(
    () => filterBases(bases.items, query, "").slice(0, MAX_BASE_RESULTS),
    [bases.items, query],
  );

  async function pickBase(base: BaseItemOption): Promise<void> {
    if (await onSelectBase(baseSwapPatch(base))) {
      setOpen(false);
      setQuery("");
    }
  }

  return (
    <div className="craft-subsection" aria-label="Base swap">
      <div className="craft-row">
        <span className="craft-label">Base</span>
        <span className="craft-current">{currentBase || "Unknown"}</span>
        <button
          type="button"
          aria-expanded={open}
          disabled={disabled}
          onClick={() => {
            setOpen(!open);
          }}
        >
          Swap base
        </button>
      </div>
      {open && (
        <div className="craft-base-swap">
          <input
            type="search"
            aria-label="Search base swap"
            placeholder="Search replacement base..."
            value={query}
            disabled={disabled}
            onChange={(event) => {
              setQuery(event.target.value);
            }}
          />
          <PickerNotice list={bases} noun="base items" />
          {bases.items.length > 0 && matches.length === 0 && (
            <p className="muted item-control-hint">No matching bases.</p>
          )}
          {matches.length > 0 && (
            <ul className="craft-picker-list" aria-label="Base swap options">
              {matches.map((base) => (
                <li key={base.label}>
                  <button
                    type="button"
                    className="craft-picker-option"
                    disabled={disabled || (base.base_type_id === null && base.name === currentBase)}
                    onClick={() => {
                      void pickBase(base);
                    }}
                  >
                    <strong>{base.label}</strong>
                    <span className="muted"> ({base.item_type})</span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </div>
  );
}

export { BaseSwapPicker };
