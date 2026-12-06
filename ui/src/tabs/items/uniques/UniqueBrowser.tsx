// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { Game, UniqueItemOption } from "../../../backend/types";
import type { JSX } from "react";
import type { PreviewEquipFn } from "../pool/use-item-diff-preview";
import { UniqueItemPicker } from "./UniqueItemPicker";
import { useGameList } from "../../use-game-list";
import { useState } from "react";

interface UniqueBrowserProps {
  readonly game: Game;
  readonly loaded: boolean;
  readonly listUniques: (game: Game) => Promise<readonly UniqueItemOption[]>;
  readonly disabled: boolean;
  /** Currently selected slot, used as preview target when a unique has no default slot. */
  readonly fallbackSlot?: string | undefined;
  /** Non-mutating stat-diff preview handler for hovering or focusing a unique. */
  readonly onPreviewEquip?: PreviewEquipFn | undefined;
  /** Called with the item text and the default slot of the chosen unique. */
  readonly onPick: (rawText: string, slot: string | null) => void;
}

/** Toggle button and unique item picker. The unique items load when the picker opens. */
function UniqueBrowser({
  game,
  loaded,
  listUniques,
  disabled,
  fallbackSlot,
  onPreviewEquip,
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
      {open && (
        <UniqueItemPicker
          uniques={uniques}
          fallbackSlot={fallbackSlot}
          onPreviewEquip={onPreviewEquip}
          onPick={onPick}
        />
      )}
    </>
  );
}

export { UniqueBrowser };
