// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The demo commands mirror the async IPC commands, and a closed display item is null as in IPC.
/* oxlint-disable typescript/require-await, unicorn/no-null */

import type { BuildView, IpcClient } from "../../types";
import {
  DISPLAY_ITEM_ID,
  fromDisplayEntry,
  openBuildItem,
  openItemText,
  refreshDisplayItem,
  saveDisplayItem,
  setDisplayItemText,
  withDisplayEntry,
} from "./display";
import type { ItemRankContext } from "./index";
import { createItemMockCommands } from "./index";

/** The item commands that take the ID of the item that they read or edit first. */
type ItemIdCommands = Pick<
  IpcClient,
  | "addItemImplicit"
  | "applyItemAffix"
  | "availableItemAffixes"
  | "corruptItem"
  | "corruptItemPreview"
  | "corruptModPreviews"
  | "crucibleModPreviews"
  | "crucibleNodes"
  | "cruciblePreview"
  | "enchantItem"
  | "enchantItemPreviews"
  | "implicitModPreviews"
  | "itemAffixPreviews"
  | "itemCorruptOptions"
  | "itemEnchantments"
  | "itemImplicitOptions"
  | "setItemAffixSlot"
  | "setItemModRange"
  | "setItemRune"
  | "setItemVariant"
  | "setItemVariantSlot"
  | "toggleItemModLine"
  | "updateItemCraft"
>;

type DisplayCommands = Pick<
  IpcClient,
  "closeDisplayItem" | "openBuildItem" | "openItemText" | "saveDisplayItem" | "setDisplayItemText"
>;

interface DisplayMockDeps extends ItemRankContext {
  /** Applies an edit to the build as an undo step. */
  readonly edit: (fn: (build: BuildView) => BuildView) => BuildView;
  /** Replaces the build without an undo step, as a change of the display item does. */
  readonly show: (fn: (build: BuildView) => BuildView) => BuildView;
}

/** The item commands of `items` that send the display item ID to `display`. */
function routeDisplayItem(items: ItemIdCommands, display: ItemIdCommands): ItemIdCommands {
  function target(itemId: number): ItemIdCommands {
    if (itemId === DISPLAY_ITEM_ID) {
      return display;
    }
    return items;
  }
  return {
    addItemImplicit: async (itemId, request) => target(itemId).addItemImplicit(itemId, request),
    applyItemAffix: async (itemId, request) => target(itemId).applyItemAffix(itemId, request),
    availableItemAffixes: async (itemId, query) =>
      target(itemId).availableItemAffixes(itemId, query),
    corruptItem: async (itemId, request) => target(itemId).corruptItem(itemId, request),
    corruptItemPreview: async (itemId, request) =>
      target(itemId).corruptItemPreview(itemId, request),
    corruptModPreviews: async (itemId, source, affixIds) =>
      target(itemId).corruptModPreviews(itemId, source, affixIds),
    crucibleModPreviews: async (itemId, modIds) =>
      target(itemId).crucibleModPreviews(itemId, modIds),
    crucibleNodes: async (itemId) => target(itemId).crucibleNodes(itemId),
    cruciblePreview: async (itemId, selections) =>
      target(itemId).cruciblePreview(itemId, selections),
    enchantItem: async (itemId, slot, line) => target(itemId).enchantItem(itemId, slot, line),
    enchantItemPreviews: async (itemId, slot, lines) =>
      target(itemId).enchantItemPreviews(itemId, slot, lines),
    implicitModPreviews: async (itemId, source, modIds) =>
      target(itemId).implicitModPreviews(itemId, source, modIds),
    itemAffixPreviews: async (itemId, affixIds) =>
      target(itemId).itemAffixPreviews(itemId, affixIds),
    itemCorruptOptions: async (itemId) => target(itemId).itemCorruptOptions(itemId),
    itemEnchantments: async (itemId) => target(itemId).itemEnchantments(itemId),
    itemImplicitOptions: async (itemId) => target(itemId).itemImplicitOptions(itemId),
    setItemAffixSlot: async (itemId, patch) => target(itemId).setItemAffixSlot(itemId, patch),
    setItemModRange: async (itemId, lineId, value) =>
      target(itemId).setItemModRange(itemId, lineId, value),
    setItemRune: async (itemId, socketIndex, runeName) =>
      target(itemId).setItemRune(itemId, socketIndex, runeName),
    setItemVariant: async (itemId, variant) => target(itemId).setItemVariant(itemId, variant),
    setItemVariantSlot: async (itemId, slot, variantId) =>
      target(itemId).setItemVariantSlot(itemId, slot, variantId),
    toggleItemModLine: async (itemId, line) => target(itemId).toggleItemModLine(itemId, line),
    updateItemCraft: async (itemId, patch) => target(itemId).updateItemCraft(itemId, patch),
  };
}

/**
 * The demo item commands with the display item of the Items tab: its commands, and the item edits
 * that change it and not the build.
 */
function createDisplayItemMockCommands(
  deps: DisplayMockDeps,
): ReturnType<typeof createItemMockCommands> & DisplayCommands {
  const { show, ...ranking } = deps;
  // An item edit can delete or move the build item of the display item.
  function edit(fn: (build: BuildView) => BuildView): BuildView {
    return deps.edit((build) => refreshDisplayItem(fn(build)));
  }
  const items = createItemMockCommands(edit, ranking);
  const display = createItemMockCommands(
    (fn) => show((build) => fromDisplayEntry(build, fn(withDisplayEntry(build)))),
    {
      ...ranking,
      loadedContext: () => {
        const context = ranking.loadedContext();
        return { ...context, build: withDisplayEntry(context.build) };
      },
    },
  );
  return {
    ...items,
    ...routeDisplayItem(items, display),
    closeDisplayItem: async () => show((build) => ({ ...build, display_item: null })),
    openBuildItem: async (itemId) => show((build) => openBuildItem(build, itemId)),
    openItemText: async (rawText) => show((build) => openItemText(build, rawText)),
    saveDisplayItem: async () => edit(saveDisplayItem),
    setDisplayItemText: async (rawText) => show((build) => setDisplayItemText(build, rawText)),
  };
}

export { createDisplayItemMockCommands };
