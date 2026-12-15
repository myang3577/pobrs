// Item text edits through the display item, as the Items tab saves them.

// The client is a mutable object that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, IpcClient } from "../../backend/types";

/** Replaces the text of build item `itemId` and saves it. */
async function saveItemText(
  client: IpcClient,
  itemId: number,
  rawText: string,
): Promise<BuildView> {
  await client.openBuildItem(itemId);
  await client.setDisplayItemText(rawText);
  return client.saveDisplayItem();
}

/** Replaces the text of the item in `slot` of the active item set and saves it. */
async function saveSlotItemText(
  client: IpcClient,
  slot: string,
  rawText: string,
): Promise<BuildView> {
  const build = await client.getBuildView();
  const item = build?.items.find((entry) => entry.slot === slot);
  if (item === undefined) {
    throw new Error(`no item in ${slot}`);
  }
  return saveItemText(client, item.id, rawText);
}

/** The text of the item in `slot` of the active item set, if any. */
async function slotItemText(client: IpcClient, slot: string): Promise<string | undefined> {
  const build = await client.getBuildView();
  return build?.items.find((item) => item.slot === slot)?.raw;
}

/** The text of the display item, if one is open. */
async function displayedItemText(client: IpcClient): Promise<string | undefined> {
  const build = await client.getBuildView();
  return build?.display_item?.raw;
}

export { displayedItemText, saveItemText, saveSlotItemText, slotItemText };
