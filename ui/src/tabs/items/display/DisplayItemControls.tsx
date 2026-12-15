// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type {
  AffixQuery,
  DisplayItemView,
  Game,
  ItemAffixPool,
  ItemCraftPatch,
  RuneOption,
  TreeGraphView,
} from "../../../backend/types";
import type { AnointRanking } from "../editor-tools/crafting/anoint/anoint-rank-settings";
import { DisplayItemDialogRow } from "./DisplayItemDialogRow";
import type { ItemControlHandlers } from "../editor-tools/item-edit-lock";
import { ItemModifierSections } from "./ItemModifierSections";
import { ItemPropertySections } from "./ItemPropertySections";
import type { JSX } from "react";
import { RuneSocketControls } from "../editor-tools/RuneSocketControls";
import { SocketSection } from "../editor-tools/crafting/sections/SocketSection";
import { VariantControl } from "../editor-tools/VariantControl";

interface DisplayItemControlsProps {
  readonly game: Game;
  /** Whether the game data of `game` is loaded. */
  readonly loaded: boolean;
  readonly buildRevision: number;
  readonly item: DisplayItemView;
  readonly tree: TreeGraphView | undefined;
  readonly availableItemAffixes:
    | ((itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>)
    | undefined;
  /** Anoint impact ranking. Set only for an item that the backend can rank. */
  readonly anointRanking: AnointRanking | undefined;
  readonly runesCatalog: readonly RuneOption[];
  readonly disabled: boolean;
  readonly handlers: ItemControlHandlers;
}

/**
 * The sections of the display item of upstream `ItemsTab`, always shown, in its order: variants,
 * sockets, dialog buttons, properties, runes, affixes, custom modifiers, and modifier rolls.
 */
function DisplayItemControls({
  game,
  loaded,
  buildRevision,
  item,
  tree,
  availableItemAffixes,
  anointRanking,
  runesCatalog,
  disabled,
  handlers,
}: DisplayItemControlsProps): JSX.Element {
  const { craft_state: craftState, controls, id } = item;
  async function patch(next: ItemCraftPatch): Promise<boolean> {
    return handlers.handleUpdateItemCraft(id, next);
  }
  return (
    <section className="item-controls" aria-label="Item controls">
      <VariantControl
        itemId={id}
        controls={controls}
        disabled={disabled}
        onSetVariant={handlers.handleSetItemVariant}
        onSetVariantSlot={handlers.handleSetItemVariantSlot}
      />
      {craftState.can_socket && (
        <SocketSection game={game} craftState={craftState} disabled={disabled} onPatch={patch} />
      )}
      <DisplayItemDialogRow
        game={game}
        loaded={loaded}
        buildRevision={buildRevision}
        item={item}
        tree={tree}
        anointRanking={anointRanking}
        disabled={disabled}
        handlers={handlers}
        onPatch={patch}
      />
      <ItemPropertySections
        game={game}
        craftState={craftState}
        disabled={disabled}
        onPatch={patch}
      />
      {game === "poe2" && (
        <RuneSocketControls
          itemId={id}
          runes={controls.runes}
          compatibleRunes={controls.compatible_runes}
          catalog={runesCatalog}
          disabled={disabled}
          onSetRune={handlers.handleSetItemRune}
        />
      )}
      <ItemModifierSections
        game={game}
        loaded={loaded}
        buildRevision={buildRevision}
        item={item}
        availableItemAffixes={availableItemAffixes}
        disabled={disabled}
        handlers={handlers}
        onPatch={patch}
      />
    </section>
  );
}

export { DisplayItemControls };
