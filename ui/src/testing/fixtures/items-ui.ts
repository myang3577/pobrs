// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Steps of the display item of the Items tab, as a user takes them.

import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect } from "vitest";

/** The display item section of the Items tab. */
function displayItemPanel(): HTMLElement {
  return screen.getByRole("region", { name: "Display item" });
}

/** Shows `rawText` as the display item with "Create custom..." and waits until it shows. */
async function createCustomItem(rawText: string): Promise<HTMLElement> {
  fireEvent.click(within(displayItemPanel()).getByRole("button", { name: "Create custom..." }));
  const dialog = screen.getByRole("dialog", { name: "Create Custom Item from Text" });
  fireEvent.change(within(dialog).getByLabelText("Item text"), { target: { value: rawText } });
  fireEvent.click(within(dialog).getByRole("button", { name: "Create" }));
  await within(displayItemPanel()).findByRole("button", { name: "Add to build" });
  return displayItemPanel();
}

/** Clicks "Add to build" or "Save" of the display item and waits until it closes. */
async function saveDisplayItem(): Promise<void> {
  const panel = displayItemPanel();
  const save =
    within(panel).queryByRole("button", { name: "Add to build" }) ??
    within(panel).getByRole("button", { name: "Save" });
  fireEvent.click(save);
  await within(displayItemPanel()).findByRole("button", { name: "Craft item..." });
}

/** Adds `rawText` to the build with "Create custom..." and "Add to build". */
async function addCustomItem(rawText: string): Promise<void> {
  await createCustomItem(rawText);
  await saveDisplayItem();
}

/** Puts the item whose title starts with `title` in `slot` with the slot drop-down. */
async function equipInSlot(slot: string, title: string): Promise<void> {
  const select = screen.getByRole<HTMLSelectElement>("combobox", { name: `Item in ${slot}` });
  const option = [...select.options].find((entry) => entry.text.startsWith(title));
  if (option === undefined) {
    throw new Error(`no ${title} in ${slot}`);
  }
  fireEvent.change(select, { target: { value: option.value } });
  await waitFor(() => {
    expect(within(select).getByRole("option", { selected: true }).textContent).toMatch(
      new RegExp(`^${title}`, "u"),
    );
  });
}

/** Adds `rawText` to the build and puts it in `slot`. */
async function equipCustomItem(slot: string, rawText: string, title: string): Promise<void> {
  await addCustomItem(rawText);
  await equipInSlot(slot, title);
}

/** Replaces the text of the display item in `panel` with the "Edit Item Text" dialog. */
async function editDisplayItemText(panel: HTMLElement, text: string): Promise<void> {
  fireEvent.click(within(panel).getByRole("button", { name: "Edit..." }));
  const dialog = screen.getByRole("dialog", { name: "Edit Item Text" });
  fireEvent.change(within(dialog).getByLabelText("Item text"), { target: { value: text } });
  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  await waitFor(() => {
    expect(screen.queryByRole("dialog", { name: "Edit Item Text" })).toBeNull();
  });
}

/** Opens the item of `slot` with the E key over the slot and waits until it shows. */
async function openSlotItem(slot: string): Promise<HTMLElement> {
  const select = screen.getByRole("combobox", { name: `Item in ${slot}` });
  const row = select.closest(".slot-row");
  if (!(row instanceof HTMLElement)) {
    throw new TypeError(`no row of ${slot}`);
  }
  fireEvent.mouseEnter(row);
  fireEvent.keyDown(document, { key: "e" });
  fireEvent.mouseLeave(row);
  await within(displayItemPanel()).findByRole("button", { name: "Save" });
  return displayItemPanel();
}

export {
  addCustomItem,
  createCustomItem,
  displayItemPanel,
  editDisplayItemText,
  equipCustomItem,
  openSlotItem,
  saveDisplayItem,
};
