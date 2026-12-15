// Helpers of the item database UI tests: the Uniques list, its filters, and the equipped items.

// The IPC client is a mutable type that the rule rejects; index 0 is the row button.
/* oxlint-disable typescript/prefer-readonly-parameter-types, eslint/no-magic-numbers */

import {
  POE1_XML,
  currentBuild,
  importBuild,
  loadData,
  openTab,
  renderApp,
} from "../../../testing/test-support";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../../backend/types";

function uniques(): HTMLElement {
  return screen.getByRole("list", { name: "Unique items" });
}

function uniqueButtons(): string[] {
  return within(uniques())
    .queryAllByRole("listitem")
    .map((item) => within(item).getAllByRole("button")[0]?.textContent ?? "");
}

/** The row button of a database item, which shows `<name>, <base>` like upstream. */
function uniqueRow(name: string): HTMLElement {
  return within(uniques()).getByRole("button", { name });
}

async function equippedText(client: IpcClient, slot: string): Promise<string | undefined> {
  const build = await currentBuild(client);
  return build.items.find((entry) => entry.slot === slot)?.raw;
}

function choose(label: string, value: string): void {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}

function search(text: string): void {
  fireEvent.change(screen.getByLabelText("Search unique items"), { target: { value: text } });
}

async function openBrowser(): Promise<IpcClient> {
  const client = await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  openTab("Items");
  await within(await screen.findByRole("list", { name: "Unique items" })).findByText(
    "Headhunter, Leather Belt",
  );
  return client;
}

export { choose, equippedText, openBrowser, search, uniqueButtons, uniqueRow, uniques };
