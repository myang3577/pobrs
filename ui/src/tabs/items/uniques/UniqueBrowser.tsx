// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { Game, ItemView, UniqueItemOption } from "../../../backend/types";
import type { JSX } from "react";
import { UniqueItemPicker } from "./UniqueItemPicker";
import type { UniquePickerActions } from "./UniqueItemPicker";
import { useGameList } from "../../use-game-list";
import { useState } from "react";

interface UniqueBrowserProps extends UniquePickerActions {
  readonly buildRevision: number;
  readonly game: Game;
  readonly items?: readonly ItemView[] | undefined;
  readonly useSecondWeaponSet?: boolean | undefined;
  readonly loaded: boolean;
  readonly listUniques: (game: Game) => Promise<readonly UniqueItemOption[]>;
  readonly disabled: boolean;
}

/** Toggle button and unique item picker. The unique items load when the picker opens. */
function UniqueBrowser({
  buildRevision,
  game,
  items,
  useSecondWeaponSet,
  loaded,
  listUniques,
  disabled,
  onPreviewEquip,
  onPick,
  onDirectEquip,
  onAddToPool,
  onRankUniques,
}: UniqueBrowserProps): JSX.Element {
  const [open, setOpen] = useState(false);
  const uniques = useGameList(listUniques, game, { enabled: open, loaded });
  return (
    <>
      <button
        type="button"
        aria-expanded={open}
        disabled={disabled}
        onClick={() => {
          setOpen(!open);
        }}
      >
        Browse Uniques
      </button>
      {open && (
        <UniqueItemPicker
          buildRevision={buildRevision}
          game={game}
          items={items}
          useSecondWeaponSet={useSecondWeaponSet}
          uniques={uniques}
          onPreviewEquip={onPreviewEquip}
          onPick={onPick}
          onDirectEquip={onDirectEquip}
          onAddToPool={onAddToPool}
          onRankUniques={onRankUniques}
        />
      )}
    </>
  );
}

export { UniqueBrowser };
