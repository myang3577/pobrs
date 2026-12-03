// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { Game, UniqueItemOption } from "../../backend/types";
import type { JSX } from "react";
import { UniqueItemPicker } from "./UniqueItemPicker";
import { useGameList } from "../use-game-list";
import { useState } from "react";

interface UniqueBrowserProps {
  readonly game: Game;
  readonly loaded: boolean;
  readonly listUniques: (game: Game) => Promise<readonly UniqueItemOption[]>;
  readonly disabled: boolean;
  /** Called with the item text and the default slot of the chosen unique. */
  readonly onPick: (rawText: string, slot: string | null) => void;
}

/** Toggle button and unique item picker. The unique items load when the picker opens. */
function UniqueBrowser({
  game,
  loaded,
  listUniques,
  disabled,
  onPick,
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
      {open && <UniqueItemPicker uniques={uniques} onPick={onPick} />}
    </>
  );
}

export { UniqueBrowser };
