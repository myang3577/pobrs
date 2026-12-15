import { useCallback, useContext, useState } from "react";
import { CrucibleDialog } from "./CrucibleDialog";
import type { CrucibleNode } from "../../../../../backend/types/affixes";
import { ItemCards } from "../../../card/computed/item-cards";
import type { ItemCraftPatch } from "../../../../../backend/types";
import type { JSX } from "react";
import { useCrucibleQuery } from "./use-crucible-query";

interface CruciblePickerProps {
  readonly itemId: number;
  readonly disabled: boolean;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

const NO_NODES = 0;

function useCrucibleNodes(itemId: number): readonly CrucibleNode[] | undefined {
  const source = useContext(ItemCards);
  const query = source?.crucibleNodes;
  const load = useCallback(async () => query?.(itemId), [query, itemId]);
  return useCrucibleQuery(load, JSON.stringify([itemId, source?.revision]));
}

/** "Add Crucible mod..." and its dialog, for an item that has Crucible nodes. */
function CruciblePicker({
  itemId,
  disabled,
  onPatch,
}: CruciblePickerProps): JSX.Element | undefined {
  const nodes = useCrucibleNodes(itemId);
  const [open, setOpen] = useState(false);
  const show = useCallback(() => {
    setOpen(true);
  }, []);
  const close = useCallback(() => {
    setOpen(false);
  }, []);
  if (nodes === undefined || nodes.length === NO_NODES) {
    return undefined;
  }
  return (
    <>
      <button type="button" disabled={disabled} onClick={show}>
        Add Crucible mod...
      </button>
      {open && (
        <CrucibleDialog
          itemId={itemId}
          nodes={nodes}
          disabled={disabled}
          onPatch={onPatch}
          close={close}
        />
      )}
    </>
  );
}

export { CruciblePicker };
