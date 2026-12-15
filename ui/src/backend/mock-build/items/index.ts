// The demo edits mirror the Rust commands, including their error text.
/* oxlint-disable eslint/max-lines, typescript/require-await, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BuildItemView,
  BuildView,
  Game,
  IpcClient,
  StatMap,
  TreeGraphView,
} from "../../types";
import {
  addItem,
  deleteItem,
  equipPoolItem,
  isMockJewelText,
  itemNameFromRaw,
  itemTitleFromRaw,
  moveItem,
  nextItemId,
  sortItemList,
  syncJewelItems,
  updateItemById,
} from "../item-pool";
import {
  mockAddImplicitText,
  mockAffixPreviews,
  mockApplyItemAffix,
  mockAvailableItemAffixes,
  mockCorruptItemText,
  mockCorruptModPreviews,
  mockCrucibleModTexts,
  mockCrucibleNodes,
  mockCrucibleText,
  mockEnchantItemText,
  mockEnchantPreviews,
  mockImplicitModPreviews,
  mockItemCorruptOptions,
  mockItemEnchantments,
  mockItemImplicitOptions,
  mockSetItemAffixSlot,
} from "./affixes";
import { parseMockItemControls, parseMockItemCraftState, runeModLines } from "../item-controls";
import { compatibleSlotsForItem } from "../../../header/item-slots";
import { createItemControlMockCommands } from "./control-edits";
import { forgetPoolItem } from "../sets";
import { isToggleableConsumableSlot } from "../../../header/game-metadata";
import { socketedJewelTexts } from "../jewels";
import { toggleModLine } from "./mod-lines";

function upsertBy<TEntry>(
  list: readonly TEntry[],
  matches: (entry: TEntry) => boolean,
  nextEntry: TEntry,
): readonly TEntry[] {
  if (list.some((entry) => matches(entry))) {
    return list.map((entry) => {
      if (matches(entry)) {
        return nextEntry;
      }
      return entry;
    });
  }
  return [...list, nextEntry];
}

function buildItemEntry(input: {
  readonly active?: boolean;
  readonly game: Game;
  readonly id: number;
  readonly rawText: string;
  readonly slot: string;
}): BuildView["items"][number] {
  const trimmedSlot = input.slot.trim();
  const trimmedText = input.rawText.trim();
  if (trimmedSlot === "" || trimmedText === "") {
    throw new Error("item slot or text is empty");
  }
  return {
    active: input.active ?? true,
    craft_state: parseMockItemCraftState(input.game, trimmedText),
    id: input.id,
    raw: trimmedText,
    slot: trimmedSlot,
    title: itemTitleFromRaw(trimmedText),
  };
}

function unequipSlotEntry(item: BuildItemView, slot: string, activeSet: number): BuildItemView {
  if (item.equipped_slot !== slot) {
    return item;
  }
  return {
    ...item,
    equipped_slot: null,
    used_in_sets: item.used_in_sets.filter((setId) => setId !== activeSet),
  };
}

function equipCustomItem(build: BuildView, slot: string, rawText: string): BuildView {
  const id = nextItemId(build.all_items);
  const nextItem = buildItemEntry({ game: build.game, id, rawText, slot });
  const unequippedPrev = build.all_items.map((item) =>
    unequipSlotEntry(item, nextItem.slot, build.active_item_set),
  );
  const isJewel = isMockJewelText(nextItem.raw);
  const all_items: readonly BuildItemView[] = [
    ...unequippedPrev,
    {
      compatible_slots: compatibleSlotsForItem({
        baseName: nextItem.craft_state.base_name,
        game: build.game,
        isJewel,
        raw: nextItem.raw,
      }),
      controls: parseMockItemControls(build.game, nextItem.raw),
      craft_state: nextItem.craft_state,
      equipped_slot: nextItem.slot,
      first_equipped: null,
      id,
      is_jewel: isJewel,
      name: itemNameFromRaw(nextItem.raw),
      raw: nextItem.raw,
      title: nextItem.title,
      used_in_sets: [build.active_item_set],
      used_in_specs: [],
    },
  ];
  return {
    ...build,
    all_items,
    items: upsertBy(build.items, (item) => item.slot === nextItem.slot, nextItem),
    jewel_items: syncJewelItems(all_items),
  };
}

function updateItemText(build: BuildView, slot: string, rawText: string): BuildView {
  const trimmedSlot = slot.trim();
  const existing = build.items.find((item) => item.slot === trimmedSlot);
  if (existing === undefined) {
    throw new Error(`equipped item in slot ${trimmedSlot} not found in the active build`);
  }
  const nextItem = buildItemEntry({
    active: existing.active,
    game: build.game,
    id: existing.id,
    rawText,
    slot,
  });
  const all_items = build.all_items.map((item) => {
    if (item.equipped_slot !== nextItem.slot) {
      return item;
    }
    const isJewel = isMockJewelText(nextItem.raw);
    return {
      ...item,
      compatible_slots: compatibleSlotsForItem({
        baseName: nextItem.craft_state.base_name,
        game: build.game,
        isJewel,
        raw: nextItem.raw,
      }),
      controls: parseMockItemControls(build.game, nextItem.raw),
      craft_state: nextItem.craft_state,
      is_jewel: isJewel,
      raw: nextItem.raw,
      title: nextItem.title,
    };
  });
  return {
    ...build,
    all_items,
    items: upsertBy(build.items, (item) => item.slot === nextItem.slot, nextItem),
    jewel_items: syncJewelItems(all_items),
  };
}

function unequipSlot(build: BuildView, slot: string): BuildView {
  const trimmedSlot = slot.trim();
  if (!build.items.some((item) => item.slot === trimmedSlot)) {
    throw new Error(`item slot ${trimmedSlot} not found in the active build`);
  }
  const all_items = build.all_items.map((item) =>
    unequipSlotEntry(item, trimmedSlot, build.active_item_set),
  );
  return {
    ...build,
    all_items,
    items: build.items.filter((item) => item.slot !== trimmedSlot),
  };
}

function toggleFlask(build: BuildView, slot: string): BuildView {
  const trimmedSlot = slot.trim();
  if (trimmedSlot === "") {
    throw new Error("item slot is empty");
  }
  if (!isToggleableConsumableSlot(build.game, trimmedSlot)) {
    throw new Error(`slot '${trimmedSlot}' is not a flask slot`);
  }
  if (!build.items.some((item) => item.slot === trimmedSlot)) {
    throw new Error(`equipped flask in slot ${trimmedSlot} not found in the active build`);
  }
  return {
    ...build,
    items: build.items.map((item) => {
      if (item.slot === trimmedSlot) {
        return { ...item, active: !item.active };
      }
      return item;
    }),
  };
}

function masteryModLines(build: BuildView, tree?: TreeGraphView): string[] {
  if (tree === undefined) {
    return [];
  }
  const allocated = new Set(build.allocated_nodes);
  const byId = new Map(tree.nodes.map((node) => [node.id, node]));
  return Object.entries(build.mastery_effects).flatMap(([nodeIdText, effectId]) => {
    const nodeId = Number(nodeIdText);
    if (!allocated.has(nodeId)) {
      return [];
    }
    const effect = byId.get(nodeId)?.mastery_effects.find((entry) => entry.id === effectId);
    return effect?.stats ?? [];
  });
}

const WEAPON_SET_1 = 1;
const WEAPON_SET_2 = 2;
const WEAPON_SET_3 = 3;

function isSlotActiveForCalc(build: BuildView, slot: string, active: boolean): boolean {
  if (isToggleableConsumableSlot(build.game, slot)) {
    return active;
  }
  if (slot === "Weapon 1" || slot === "Weapon 2") {
    return build.weapon_set === WEAPON_SET_1;
  }
  if (slot === "Weapon 1 Swap" || slot === "Weapon 2 Swap") {
    return build.weapon_set === WEAPON_SET_2;
  }
  if (slot === "Weapon 1 Set 3" || slot === "Weapon 2 Set 3") {
    return build.weapon_set === WEAPON_SET_3;
  }
  return true;
}

const MIDPOINT_DIVISOR = 2;
const ZERO = 0;
const LEADING_TAGS = /^(?:\{[^}]*\})+/u;

/** Modifier lines of equipped items, mastery effects, and custom modifier blocks. */
function customModLines(build: BuildView): readonly string[] {
  const blockTexts = build.custom_mod_blocks
    .filter((block) => block.enabled && block.text !== "")
    .map((block) => block.text);
  if (blockTexts.length > ZERO) {
    return blockTexts;
  }
  return [build.config.find((input) => input.name === "customMods")?.value ?? ""];
}

function modLines(build: BuildView, tree?: TreeGraphView): string[] {
  const custom = customModLines(build);
  const choiceLines = [
    ...masteryModLines(build, tree),
    ...build.node_overrides
      .filter((entry) => build.allocated_nodes.includes(entry.node_id))
      .flatMap((entry) => entry.stats),
  ];
  const activeItems = build.items.filter((item) =>
    isSlotActiveForCalc(build, item.slot, item.active),
  );
  const activeItemRaw = activeItems.map((item) => item.raw);
  const activeRuneLines = activeItems.flatMap((item) =>
    runeModLines(build.game, item.slot, item.raw),
  );
  return [
    ...activeItemRaw,
    ...activeRuneLines,
    ...socketedJewelTexts(build),
    ...custom,
    ...choiceLines,
  ].flatMap((text) => text.split("\n"));
}

/** The text of an active modifier line without its tags, such as `{custom}`. */
function activeModText(line: string): string {
  if (line.includes("{disabled}")) {
    return "";
  }
  return line.trim().replace(LEADING_TAGS, "");
}

function parseModAmount(line: string, pattern: RegExp): number {
  const groups = pattern.exec(activeModText(line))?.groups;
  if (groups === undefined) {
    return ZERO;
  }
  if (groups["amount"] !== undefined) {
    return Number(groups["amount"]);
  }
  if (groups["min"] !== undefined && groups["max"] !== undefined) {
    return Math.round((Number(groups["min"]) + Number(groups["max"])) / MIDPOINT_DIVISOR);
  }
  return ZERO;
}

function sumModStat(build: BuildView, pattern: RegExp, tree?: TreeGraphView): number {
  let total = 0;
  for (const line of modLines(build, tree)) {
    total += parseModAmount(line, pattern);
  }
  return total;
}

interface ExtraModBonuses {
  readonly armour: number;
  readonly coldResist: number;
  readonly evasion: number;
  readonly fireResist: number;
  readonly life: number;
  readonly lightningResist: number;
  readonly spirit: number;
  readonly str: number;
}

const VALUE_OR_RANGE = String.raw`(?:\((?<min>\d+)-(?<max>\d+)\)|(?<amount>\d+))`;

function extraModBonuses(build: BuildView, tree?: TreeGraphView): ExtraModBonuses {
  return {
    armour: sumModStat(build, new RegExp(`^\\+${VALUE_OR_RANGE}\\s+to Armour`, "u"), tree),
    coldResist: sumModStat(
      build,
      new RegExp(`^\\+${VALUE_OR_RANGE}%\\s+to Cold Resistance`, "u"),
      tree,
    ),
    evasion: sumModStat(build, new RegExp(`^\\+${VALUE_OR_RANGE}\\s+to Evasion Rating`, "u"), tree),
    fireResist: sumModStat(
      build,
      new RegExp(`^\\+${VALUE_OR_RANGE}%\\s+to Fire Resistance`, "u"),
      tree,
    ),
    life: sumModStat(build, new RegExp(`^\\+${VALUE_OR_RANGE}\\s+to maximum Life`, "u"), tree),
    lightningResist: sumModStat(
      build,
      new RegExp(`^\\+${VALUE_OR_RANGE}%\\s+to Lightning Resistance`, "u"),
      tree,
    ),
    spirit: sumModStat(build, new RegExp(`^\\+${VALUE_OR_RANGE}\\s+to Spirit`, "u"), tree),
    str: sumModStat(build, new RegExp(`^\\+${VALUE_OR_RANGE}\\s+to Strength`, "u"), tree),
  };
}

interface ItemRankContext {
  readonly activeGame: () => Game;
  readonly loaded: ReadonlySet<Game>;
  readonly loadedContext: () => {
    readonly baseStats: StatMap;
    readonly build: BuildView;
    readonly tree: TreeGraphView;
  };
  readonly recalculate: (build: BuildView, baseStats: StatMap, tree: TreeGraphView) => BuildView;
}

type ItemMockCommands = ReturnType<typeof createItemControlMockCommands> &
  Pick<
    IpcClient,
    | "addItem"
    | "addItemImplicit"
    | "applyItemAffix"
    | "availableItemAffixes"
    | "corruptItem"
    | "corruptItemPreview"
    | "corruptModPreviews"
    | "crucibleNodes"
    | "crucibleModPreviews"
    | "cruciblePreview"
    | "deleteItem"
    | "deleteItems"
    | "enchantItem"
    | "enchantItemPreviews"
    | "equipCustomItem"
    | "equipPoolItem"
    | "implicitModPreviews"
    | "itemAffixPreviews"
    | "setItemAffixSlot"
    | "itemCard"
    | "itemCorruptOptions"
    | "itemEnchantments"
    | "itemImplicitOptions"
    | "migratedItemText"
    | "moveItem"
    | "setCharacterRune"
    | "sortItemList"
    | "toggleFlask"
    | "toggleItemModLine"
    | "unequipSlot"
  >;

function setCharacterRune(build: BuildView, slot: string, rune: string | null): BuildView {
  const character_runes = build.character_runes.map((entry) => {
    if (entry.slot !== slot) {
      return entry;
    }
    return { ...entry, rune };
  });
  return { ...build, character_runes };
}

function deletePoolItem(build: BuildView, itemId: number): BuildView {
  return forgetPoolItem(build, deleteItem(build, itemId), itemId);
}

function createItemMockCommands(
  edit: (fn: (build: BuildView) => BuildView) => BuildView,
  ranking: ItemRankContext,
): ItemMockCommands {
  const controls = createItemControlMockCommands(edit);
  return {
    ...controls,
    addItem: async (rawText) => edit((build) => addItem(build, rawText)),
    addItemImplicit: async (itemId, request) => {
      ranking.loadedContext();
      return edit((build) =>
        updateItemById(build, itemId, mockAddImplicitText(build, itemId, request)),
      );
    },
    applyItemAffix: async (itemId, request) => {
      ranking.loadedContext();
      return edit((build) => mockApplyItemAffix(build, itemId, request));
    },
    availableItemAffixes: async (itemId, query = {}) => {
      const { build } = ranking.loadedContext();
      return mockAvailableItemAffixes(build, itemId, query);
    },
    corruptItem: async (itemId, request) => {
      ranking.loadedContext();
      return edit((build) =>
        updateItemById(build, itemId, mockCorruptItemText(build, itemId, request)),
      );
    },
    corruptItemPreview: async (itemId, request) =>
      mockCorruptItemText(ranking.loadedContext().build, itemId, request),
    corruptModPreviews: async (itemId, source, affixIds) =>
      mockCorruptModPreviews(ranking.loadedContext().build, itemId, { affixIds, source }),
    crucibleModPreviews: async (itemId, modIds) =>
      mockCrucibleModTexts(ranking.loadedContext().build, itemId, modIds),
    crucibleNodes: async (itemId) => mockCrucibleNodes(ranking.loadedContext().build, itemId),
    cruciblePreview: async (itemId, selections) =>
      mockCrucibleText(ranking.loadedContext().build, itemId, selections),
    deleteItem: async (itemId) => edit((build) => deletePoolItem(build, itemId)),
    deleteItems: async (itemIds) =>
      edit((build) => {
        let next = build;
        for (const itemId of itemIds) {
          next = deletePoolItem(next, itemId);
        }
        return next;
      }),
    enchantItem: async (itemId, slot, line) => {
      ranking.loadedContext();
      return edit((build) =>
        updateItemById(build, itemId, mockEnchantItemText(build, itemId, { line, slot })),
      );
    },
    enchantItemPreviews: async (itemId, slot, lines) =>
      mockEnchantPreviews(ranking.loadedContext().build, itemId, { lines, slot }),
    equipCustomItem: async (slot, rawText) =>
      edit((build) => equipCustomItem(build, slot, rawText)),
    equipPoolItem: async (itemId, slot) => edit((build) => equipPoolItem(build, itemId, slot)),
    implicitModPreviews: async (itemId, source, modIds) =>
      mockImplicitModPreviews(ranking.loadedContext().build, itemId, { modIds, source }),
    itemAffixPreviews: async (itemId, affixIds) => {
      const { build } = ranking.loadedContext();
      return mockAffixPreviews(build, itemId, affixIds);
    },
    itemCard: async () => {
      throw new Error("the demo does not compute item cards");
    },
    itemCorruptOptions: async (itemId) =>
      mockItemCorruptOptions(ranking.loadedContext().build, itemId),
    itemEnchantments: async (itemId) => mockItemEnchantments(ranking.loadedContext().build, itemId),
    itemImplicitOptions: async (itemId) =>
      mockItemImplicitOptions(ranking.loadedContext().build, itemId),
    // The demo has no equipped item data to copy from.
    migratedItemText: async (rawText) => rawText,
    moveItem: async (itemId, beforeId) => edit((build) => moveItem(build, itemId, beforeId)),
    setCharacterRune: async (slot, runeName) =>
      edit((build) => setCharacterRune(build, slot, runeName)),
    setItemAffixSlot: async (itemId, patch) => {
      ranking.loadedContext();
      return edit((build) => mockSetItemAffixSlot(build, itemId, patch));
    },
    sortItemList: async () => edit((build) => sortItemList(build)),
    toggleFlask: async (slot) => edit((build) => toggleFlask(build, slot)),
    toggleItemModLine: async (itemId, line) => edit((build) => toggleModLine(build, itemId, line)),
    unequipSlot: async (slot) => edit((build) => unequipSlot(build, slot)),
    updateItemCraft: async (itemId, patch) => {
      if (patch.crucible === undefined) {
        return controls.updateItemCraft(itemId, patch);
      }
      const nodes = patch.crucible;
      return edit((build) => updateItemById(build, itemId, mockCrucibleText(build, itemId, nodes)));
    },
  };
}

export type { ItemRankContext };
export {
  createItemMockCommands,
  equipCustomItem,
  extraModBonuses,
  unequipSlot,
  updateItemText,
  upsertBy,
};
