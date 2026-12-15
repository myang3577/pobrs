// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { CorruptItemRequest, Game } from "../../../../../backend/types";
import { CorruptItemDialog } from "./CorruptItemDialog";
import { DialogTriggerButton } from "../DialogTriggerButton";
import type { JSX } from "react";

interface CorruptButtonProps {
  readonly game: Game;
  readonly itemId: number;
  readonly loaded: boolean;
  readonly disabled: boolean;
  readonly onCorrupt: (itemId: number, request: CorruptItemRequest) => Promise<boolean>;
}

/** Upstream "Corrupt..." button (`ItemsTab.lua:597-602`, `PoE 2 ItemsTab.lua:678-683`). */
function CorruptButton({
  game,
  itemId,
  loaded,
  disabled,
  onCorrupt,
}: CorruptButtonProps): JSX.Element {
  return (
    <DialogTriggerButton
      label="Corrupt..."
      disabled={disabled || !loaded}
      renderDialog={(onClose) => (
        <CorruptItemDialog
          game={game}
          itemId={itemId}
          disabled={disabled}
          onApply={async (request) => onCorrupt(itemId, request)}
          onClose={onClose}
        />
      )}
    />
  );
}

export { CorruptButton };
