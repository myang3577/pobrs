// Missing stats of a build without a calculation read clearer as zero.
/* oxlint-disable eslint/no-magic-numbers */

import type { BuildView, Game, RuneOption } from "../backend/types";
import type { CharacterLimits } from "./items/uniques/unique-filters";
import type { DisplayItemOpeners } from "./items/display/use-display-item";
import type { ItemsTabProps } from "./items/layout/items-tab-props";
import { NO_SETS } from "./items/pool/list/set-names";
import type { SetNames } from "./items/pool/list/set-names";
import type { SharedItems } from "./items/pool/shared/use-shared-items";
import { equipmentSlots } from "./items/slots/equipment-slots";
import { useAnointRankSettings } from "./items/editor-tools/crafting/anoint/anoint-rank-settings";
import { useDisplayItemOpeners } from "./items/display/use-display-item";
import { useGameList } from "./use-game-list";
import { useMemo } from "react";
import { useSharedItems } from "./items/pool/shared/use-shared-items";

const NO_ITEMS: BuildView["all_items"] = [];

interface ItemsTabState {
  readonly activeGame: Game;
  readonly allItems: BuildView["all_items"];
  readonly anointRankSettings: ReturnType<typeof useAnointRankSettings>;
  readonly character: CharacterLimits;
  readonly equipmentSlots: readonly string[];
  /** The openers of the display item. */
  readonly openers: DisplayItemOpeners;
  readonly runes: readonly RuneOption[];
  readonly setNames: SetNames;
  readonly shared: SharedItems;
}

/** The level and attributes of the character, which limit the items that it can use. */
function useCharacterLimits(build: BuildView | undefined): CharacterLimits {
  const level = build?.level ?? 0;
  const strength = build?.stats["Str"] ?? 0;
  const dexterity = build?.stats["Dex"] ?? 0;
  const intelligence = build?.stats["Int"] ?? 0;
  return useMemo(
    () => ({ dexterity, intelligence, level, strength }),
    [dexterity, intelligence, level, strength],
  );
}

function useItemsTabState(props: ItemsTabProps): ItemsTabState {
  const activeGame = props.build?.game ?? props.game;
  const anointRankSettings = useAnointRankSettings();
  const shared = useSharedItems(props.sharedItems, props.build?.game);
  const openers = useDisplayItemOpeners(props.edits, props.build !== undefined);
  const runes = useGameList(props.listRunes, activeGame, {
    enabled: props.build !== undefined && activeGame === "poe2",
    loaded: props.loaded,
  });
  return {
    activeGame,
    allItems: props.build?.all_items ?? NO_ITEMS,
    anointRankSettings,
    character: useCharacterLimits(props.build),
    equipmentSlots: equipmentSlots(activeGame, props.build),
    openers,
    runes: runes.items,
    setNames: props.build ?? NO_SETS,
    shared,
  };
}

export { useItemsTabState };
