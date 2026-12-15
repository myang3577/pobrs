// The left column of the Items tab, as upstream `ItemsTab` lays it out.

import type { BuildView, Game } from "../../../backend/types";
import { CharacterRunes } from "../slots/runes/CharacterRunes";
import { EquipmentList } from "../slots/EquipmentList";
import { ItemSetControls } from "../../sets/ItemSetControls";
import type { ItemsTabProps } from "./items-tab-props";
import type { JSX } from "react";
import { PassiveTreeSlots } from "../slots/tree/PassiveTreeSlots";

const NO_RUNES: BuildView["character_runes"] = [];

interface EquipmentColumnProps {
  readonly tab: ItemsTabProps;
  readonly game: Game;
  readonly build: BuildView | undefined;
  readonly slots: readonly string[];
  readonly onOpenItem: (itemId: number) => void;
}

/**
 * The item set selector, the equipped item slots, the `PoE` 2 rune slots of the character, and the
 * passive tree selector with the jewel sockets of the tree.
 */
function EquipmentColumn({
  tab,
  game,
  build,
  slots,
  onOpenItem,
}: EquipmentColumnProps): JSX.Element {
  const { edits } = tab;
  return (
    <div className="items-equipment">
      {build !== undefined && (
        <ItemSetControls build={build} edits={edits} sharedSets={tab.sharedItems} />
      )}
      <EquipmentList
        game={game}
        build={build}
        slots={slots}
        edits={edits}
        onOpenItem={onOpenItem}
      />
      <CharacterRunes
        slots={build?.character_runes ?? NO_RUNES}
        onSetRune={edits.handleSetCharacterRune}
      />
      {build !== undefined && <PassiveTreeSlots build={build} tab={tab} onOpenItem={onOpenItem} />}
    </div>
  );
}

export { EquipmentColumn };
