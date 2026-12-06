// The demo edits mirror the Rust commands, including their error text.
/* oxlint-disable typescript/require-await, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView, BuildView, IpcClient, TreeGraphView } from "../types";
import {
  addItem,
  deleteItem,
  isMockJewelText,
  itemTitleFromRaw,
  nextItemId,
  syncJewelItems,
  updateItemById,
} from "./item-pool";
import { createItemControlMockCommands } from "./item-control-edits";
import { isToggleableConsumableSlot } from "../../header/game-metadata";
import { parseMockItemControls } from "./item-controls";
import { socketedJewelTexts } from "./jewels";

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
  const nextItem = buildItemEntry({ id, rawText, slot });
  const unequippedPrev = build.all_items.map((item) =>
    unequipSlotEntry(item, nextItem.slot, build.active_item_set),
  );
  const all_items: readonly BuildItemView[] = [
    ...unequippedPrev,
    {
      controls: parseMockItemControls(build.game, nextItem.raw),
      equipped_slot: nextItem.slot,
      id,
      is_jewel: isMockJewelText(nextItem.raw),
      raw: nextItem.raw,
      title: nextItem.title,
      used_in_sets: [build.active_item_set],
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
  const nextItem = buildItemEntry({ active: existing.active, id: existing.id, rawText, slot });
  const all_items = build.all_items.map((item) => {
    if (item.equipped_slot !== nextItem.slot) {
      return item;
    }
    return {
      ...item,
      controls: parseMockItemControls(build.game, nextItem.raw),
      is_jewel: isMockJewelText(nextItem.raw),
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

function isSlotActiveForCalc(build: BuildView, slot: string, active: boolean): boolean {
  if (isToggleableConsumableSlot(build.game, slot)) {
    return active;
  }
  if (slot === "Weapon 1" || slot === "Weapon 2") {
    return !build.use_second_weapon_set;
  }
  if (slot === "Weapon 1 Swap" || slot === "Weapon 2 Swap") {
    return build.use_second_weapon_set;
  }
  return true;
}

const MIDPOINT_DIVISOR = 2;
const ZERO = 0;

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
  const masteryLines = masteryModLines(build, tree);
  const activeItemRaw = build.items
    .filter((item) => isSlotActiveForCalc(build, item.slot, item.active))
    .map((item) => item.raw);
  return [...activeItemRaw, ...socketedJewelTexts(build), ...custom, ...masteryLines].flatMap(
    (text) => text.split("\n"),
  );
}

function parseModAmount(line: string, pattern: RegExp): number {
  const groups = pattern.exec(line.trim())?.groups;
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
    str: sumModStat(build, new RegExp(`^\\+${VALUE_OR_RANGE}\\s+to Strength`, "u"), tree),
  };
}

type ItemMockCommands = ReturnType<typeof createItemControlMockCommands> &
  Pick<
    IpcClient,
    | "addItem"
    | "deleteItem"
    | "equipCustomItem"
    | "toggleFlask"
    | "unequipSlot"
    | "updateItemById"
    | "updateItemText"
  >;

function createItemMockCommands(
  edit: (fn: (build: BuildView) => BuildView) => BuildView,
): ItemMockCommands {
  return {
    ...createItemControlMockCommands(edit),
    addItem: async (rawText) => edit((build) => addItem(build, rawText)),
    deleteItem: async (itemId) => edit((build) => deleteItem(build, itemId)),
    equipCustomItem: async (slot, rawText) =>
      edit((build) => equipCustomItem(build, slot, rawText)),
    toggleFlask: async (slot) => edit((build) => toggleFlask(build, slot)),
    unequipSlot: async (slot) => edit((build) => unequipSlot(build, slot)),
    updateItemById: async (itemId, rawText) =>
      edit((build) => updateItemById(build, itemId, rawText)),
    updateItemText: async (slot, rawText) => edit((build) => updateItemText(build, slot, rawText)),
  };
}

export { createItemMockCommands, equipCustomItem, extraModBonuses, updateItemText, upsertBy };
