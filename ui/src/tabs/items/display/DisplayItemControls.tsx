// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry readonly control metadata, craft state, and rune catalogs.

import type {
  AffixQuery,
  BaseItemOption,
  DisplayItemView,
  Game,
  ItemAffixPool,
  ItemCraftPatch,
  RuneOption,
  TreeGraphView,
} from "../../../backend/types";
import { AnointButtons } from "../editor-tools/crafting/anoint/AnointButtons";
import type { AnointRanking } from "../editor-tools/crafting/anoint/anoint-rank-settings";
import type { ItemControlHandlers } from "../editor-tools/item-edit-lock";
import { ItemModifierSections } from "./ItemModifierSections";
import { ItemPropertySections } from "./ItemPropertySections";
import type { JSX } from "react";
import { RuneSocketControls } from "../editor-tools/RuneSocketControls";
import { SocketSection } from "../editor-tools/crafting/sections/SocketSection";
import { VariantControl } from "../editor-tools/VariantControl";

const NO_ANOINTS = 0;

interface DisplayItemControlsProps {
  readonly game: Game;
  /** Whether the game data of `game` is loaded. */
  readonly loaded: boolean;
  readonly buildRevision: number;
  readonly item: DisplayItemView;
  readonly tree: TreeGraphView | undefined;
  readonly listBaseItems: (game: Game) => Promise<readonly BaseItemOption[]>;
  readonly availableItemAffixes:
    | ((itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>)
    | undefined;
  /** Anoint impact ranking. Set only for an item that the backend can rank. */
  readonly anointRanking: AnointRanking | undefined;
  readonly runesCatalog: readonly RuneOption[];
  readonly disabled: boolean;
  readonly handlers: ItemControlHandlers;
}

/** Anoint ranking needs the game data. */
function rankingWhenLoaded(
  loaded: boolean,
  anointRanking: AnointRanking | undefined,
): AnointRanking | undefined {
  if (!loaded) {
    return undefined;
  }
  return anointRanking;
}

/**
 * The sections of the display item of upstream `ItemsTab`, always shown, in its order: variants,
 * sockets, anoints, influences, quality, catalyst, cluster jewel, runes, affixes, custom modifiers,
 * and modifier rolls.
 */
function DisplayItemControls({
  game,
  loaded,
  buildRevision,
  item,
  tree,
  listBaseItems,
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
      {craftState.anoint_slots !== NO_ANOINTS && (
        <div className="craft-row">
          <AnointButtons
            game={game}
            anoints={craftState.anoints}
            slotCount={craftState.anoint_slots}
            tree={tree}
            buildRevision={buildRevision}
            anointRanking={rankingWhenLoaded(loaded, anointRanking)}
            disabled={disabled}
            onApply={async (slot, notable) => patch({ anoint: { notable, slot } })}
          />
        </div>
      )}
      <ItemPropertySections
        game={game}
        loaded={loaded}
        craftState={craftState}
        listBaseItems={listBaseItems}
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
