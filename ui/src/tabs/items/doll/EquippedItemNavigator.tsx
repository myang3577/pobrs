import type { Game, ItemView } from "../../../backend/types";
import { ItemList } from "../ItemList";
import type { JSX } from "react";
import { PaperDoll } from "./PaperDoll";

interface EquippedItemNavigatorProps {
  readonly game: Game;
  readonly items: readonly ItemView[];
  readonly selected: ItemView | undefined;
  /** Whether weapon set II is active. */
  readonly useSecondWeaponSet: boolean;
  readonly onSelect: (slot: string) => void;
  readonly onToggleFlask: (slot: string) => Promise<boolean>;
  readonly onUnequip: (slot: string) => Promise<boolean>;
}

/** Paper doll and slot list that select an equipped item of the active item set. */
function EquippedItemNavigator({
  game,
  items,
  selected,
  useSecondWeaponSet,
  onSelect,
  onToggleFlask,
  onUnequip,
}: EquippedItemNavigatorProps): JSX.Element {
  return (
    <div className="items-side">
      <PaperDoll
        game={game}
        items={items}
        selected={selected}
        useSecondWeaponSet={useSecondWeaponSet}
        onSelect={onSelect}
      />
      <ItemList
        game={game}
        items={items}
        selected={selected}
        onSelect={onSelect}
        onToggleFlask={onToggleFlask}
        onUnequip={onUnequip}
      />
    </div>
  );
}

export { EquippedItemNavigator };
