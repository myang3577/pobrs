import type { Game, ItemSetSummary } from "../../../backend/types";
import { slotsTooltip, useSharedItemSets } from "./use-shared-item-sets";
import { useCallback, useMemo } from "react";
import type { JSX } from "react";
import { SetManager } from "../manager/SetManager";
import type { SetManagerOptions } from "../manager/use-set-manager";
import type { SharedSetQueries } from "./use-shared-item-sets";

interface ItemSetManagerOptions {
  readonly commands: SharedSetQueries;
  readonly game: Game;
  readonly handleAdd: (id: number, position: number) => Promise<boolean>;
}

type ItemSetManagerState = Omit<SetManagerOptions, "sets"> & {
  readonly sets: readonly ItemSetSummary[];
};

interface ItemSetManagerProps {
  readonly manager: ItemSetManagerState;
  readonly shared: ItemSetManagerOptions;
}

function ItemSetManager({ manager, shared }: ItemSetManagerProps): JSX.Element {
  const { commands, game, handleAdd } = shared;
  const library = useSharedItemSets(commands.listSharedItemSets, game);
  const controls = useMemo(
    () => ({ commands, library, onAdd: handleAdd }),
    [commands, library, handleAdd],
  );
  const tooltip = useCallback((id: number) => slotsTooltip(manager.sets, id), [manager.sets]);
  return <SetManager manager={manager} shared={controls} tooltip={tooltip} />;
}

export { ItemSetManager };
export type { ItemSetManagerOptions };
