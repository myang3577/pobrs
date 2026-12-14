import type { Game } from "../../../backend/types";
import type { JSX } from "react";
import { SetManager } from "../manager/SetManager";
import type { SetManagerOptions } from "../manager/use-set-manager";
import type { SharedSetQueries } from "./use-shared-item-sets";
import { useMemo } from "react";
import { useSharedItemSets } from "./use-shared-item-sets";

interface ItemSetManagerOptions {
  readonly commands: SharedSetQueries;
  readonly game: Game;
  readonly handleAdd: (id: number, position: number) => Promise<boolean>;
}

interface ItemSetManagerProps {
  readonly manager: SetManagerOptions;
  readonly shared: ItemSetManagerOptions;
}

function ItemSetManager({ manager, shared }: ItemSetManagerProps): JSX.Element {
  const { commands, game, handleAdd } = shared;
  const library = useSharedItemSets(commands.listSharedItemSets, game);
  const controls = useMemo(
    () => ({ commands, library, onAdd: handleAdd }),
    [commands, library, handleAdd],
  );
  return <SetManager manager={manager} shared={controls} />;
}

export { ItemSetManager };
export type { ItemSetManagerOptions };
