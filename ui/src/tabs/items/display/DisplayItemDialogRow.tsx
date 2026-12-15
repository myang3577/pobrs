// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { DisplayItemView, Game, ItemCraftPatch, TreeGraphView } from "../../../backend/types";
import { AddImplicitButton } from "./dialogs/implicit/AddImplicitButton";
import { AnointButtons } from "../editor-tools/crafting/anoint/AnointButtons";
import type { AnointRanking } from "../editor-tools/crafting/anoint/anoint-rank-settings";
import { CorruptButton } from "./dialogs/corrupt/CorruptButton";
import { EnchantButtons } from "./dialogs/enchant/EnchantButtons";
import type { ItemControlHandlers } from "../editor-tools/item-edit-lock";
import type { JSX } from "react";

const NONE = 0;

interface DisplayItemDialogRowProps {
  readonly game: Game;
  readonly loaded: boolean;
  readonly buildRevision: number;
  readonly item: DisplayItemView;
  readonly tree: TreeGraphView | undefined;
  readonly anointRanking: AnointRanking | undefined;
  readonly disabled: boolean;
  readonly handlers: ItemControlHandlers;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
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

/** Upstream row of item modification dialogs: Enchant, Anoint, Corrupt, and Add Implicit. */
function DisplayItemDialogRow({
  game,
  loaded,
  buildRevision,
  item,
  tree,
  anointRanking,
  disabled,
  handlers,
  onPatch,
}: DisplayItemDialogRowProps): JSX.Element | undefined {
  const { craft_state: craftState, id } = item;
  const enchantCount = craftState.mods.filter((mod) => mod.tag === "enchant").length;
  const visible =
    craftState.enchant_slots !== NONE ||
    craftState.anoint_slots !== NONE ||
    craftState.can_corrupt ||
    craftState.can_add_implicit;
  if (!visible) {
    return undefined;
  }
  return (
    <div className="craft-row">
      <EnchantButtons
        itemId={id}
        slotCount={craftState.enchant_slots}
        enchantCount={enchantCount}
        loaded={loaded}
        disabled={disabled}
        onEnchant={handlers.handleEnchantItem}
      />
      {craftState.anoint_slots !== NONE && (
        <AnointButtons
          game={game}
          anoints={craftState.anoints}
          slotCount={craftState.anoint_slots}
          tree={tree}
          buildRevision={buildRevision}
          anointRanking={rankingWhenLoaded(loaded, anointRanking)}
          disabled={disabled}
          onApply={async (slot, notable) => onPatch({ anoint: { notable, slot } })}
        />
      )}
      {craftState.can_corrupt && (
        <CorruptButton
          game={game}
          itemId={id}
          loaded={loaded}
          disabled={disabled}
          onCorrupt={handlers.handleCorruptItem}
        />
      )}
      {craftState.can_add_implicit && (
        <AddImplicitButton
          itemId={id}
          loaded={loaded}
          disabled={disabled}
          onAddImplicit={handlers.handleAddItemImplicit}
        />
      )}
    </div>
  );
}

export { DisplayItemDialogRow };
