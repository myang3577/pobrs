// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView, Game, RuneOption } from "../backend/types";
import { useMemo, useState } from "react";
import type { CharacterLimits } from "./items/uniques/unique-filters";
import type { ItemsTabProps } from "./items/layout/items-tab-props";
import { NO_SETS } from "./items/pool/list/set-names";
import type { SetNames } from "./items/pool/list/set-names";
import type { SharedItems } from "./items/pool/shared/use-shared-items";
import { selectedSlotState } from "./items/slots/selected-slot";
import { useAnointRankSettings } from "./items/editor-tools/crafting/anoint/anoint-rank-settings";
import { useGameList } from "./use-game-list";
import { useSharedItems } from "./items/pool/shared/use-shared-items";

interface ItemsTabState {
  readonly activeGame: Game;
  readonly affixOpen: boolean;
  readonly allItems: BuildView["all_items"];
  readonly anointRankSettings: ReturnType<typeof useAnointRankSettings>;
  readonly character: CharacterLimits;
  readonly craftOpen: boolean;
  readonly equipmentSlots: readonly string[];
  readonly items: BuildView["items"];
  readonly runes: readonly RuneOption[];
  readonly selected: BuildView["items"][number] | undefined;
  readonly selectedBuildItem: BuildView["all_items"][number] | undefined;
  readonly setNames: SetNames;
  readonly handleAffixOpenChange: (open: boolean) => void;
  readonly handleCraftOpenChange: (open: boolean) => void;
  readonly handleSelectSlot: (slot: string) => void;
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
  const [slot, setSlot] = useState("");
  const [craftOpen, setCraftOpen] = useState(false);
  const [affixOpen, setAffixOpen] = useState(false);
  const anointRankSettings = useAnointRankSettings();
  const shared = useSharedItems(props.sharedItems, props.build?.game);
  const selection = selectedSlotState(props.build, slot, activeGame);
  const runes = useGameList(props.listRunes, activeGame, {
    enabled: props.build !== undefined && activeGame === "poe2",
    loaded: props.loaded,
  });
  return {
    ...selection,
    activeGame,
    affixOpen,
    anointRankSettings,
    character: useCharacterLimits(props.build),
    craftOpen,
    handleAffixOpenChange: setAffixOpen,
    handleCraftOpenChange: setCraftOpen,
    handleSelectSlot: setSlot,
    runes: runes.items,
    setNames: props.build ?? NO_SETS,
    shared,
  };
}

export { useItemsTabState };
