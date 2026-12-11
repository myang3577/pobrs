import { ItemList } from "../ItemList";
import type { JSX } from "react";
import { PaperDoll } from "./PaperDoll";
import type { PaperDollProps } from "./PaperDoll";

interface EquippedItemNavigatorProps extends PaperDollProps {
  readonly onUnequip: (slot: string) => Promise<boolean>;
}

/** Paper doll and slot list that select an equipped item of the active item set. */
function EquippedItemNavigator({
  game,
  slots,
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
        slots={slots}
        items={items}
        selected={selected}
        useSecondWeaponSet={useSecondWeaponSet}
        onSelect={onSelect}
        onToggleFlask={onToggleFlask}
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
