import type { JSX, ReactNode } from "react";
import type { CharacterRuneSlot } from "../../../backend/types";
import { CharacterRunes } from "./CharacterRunes";
import { ItemList } from "../ItemList";
import { PaperDoll } from "./PaperDoll";
import type { PaperDollProps } from "./PaperDoll";

interface EquippedItemNavigatorProps extends PaperDollProps {
  readonly characterRunes: readonly CharacterRuneSlot[];
  readonly onSetCharacterRune: (slot: string, runeName: string | null) => Promise<boolean>;
  readonly onUnequip: (slot: string) => Promise<boolean>;
  /** Controls of the selected slot below the paper doll. */
  readonly children?: ReactNode;
}

/** Paper doll and slot list that select an equipped item of the active item set. */
function EquippedItemNavigator({
  characterRunes,
  onSetCharacterRune,
  game,
  slots,
  items,
  selectedSlot,
  weaponSet,
  weaponSetCount,
  onSelect,
  onToggleFlask,
  onDropItem,
  onUnequip,
  children,
}: EquippedItemNavigatorProps): JSX.Element {
  return (
    <div className="items-side">
      <PaperDoll
        game={game}
        slots={slots}
        items={items}
        selectedSlot={selectedSlot}
        weaponSet={weaponSet}
        weaponSetCount={weaponSetCount}
        onSelect={onSelect}
        onToggleFlask={onToggleFlask}
        onDropItem={onDropItem}
      />
      {children}
      <CharacterRunes slots={characterRunes} onSetRune={onSetCharacterRune} />
      <ItemList
        game={game}
        items={items}
        selectedSlot={selectedSlot}
        onSelect={onSelect}
        onToggleFlask={onToggleFlask}
        onUnequip={onUnequip}
      />
    </div>
  );
}

export { EquippedItemNavigator };
