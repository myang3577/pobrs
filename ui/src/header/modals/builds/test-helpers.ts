// Steps of the tests that use the saved builds dialog.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { POE1_XML, currentNotes, importBuild, openTab } from "../../../testing/test-support";
import { expect, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../../backend/types";

async function openBuilds(): Promise<HTMLElement> {
  fireEvent.click(screen.getByRole("button", { name: "Builds" }));
  return screen.findByRole("dialog", { name: "Saved builds" });
}

async function savedPaths(client: IpcClient): Promise<readonly string[]> {
  const { builds } = await client.listSavedBuilds();
  return builds.map(({ path }) => path);
}

function closeBuilds(dialog: HTMLElement): void {
  fireEvent.click(within(dialog).getByRole("button", { name: "Close" }));
}

/** Saves the active build as `name` in the open folder, and waits until its row is selected. */
async function saveAs(dialog: HTMLElement, name: string): Promise<void> {
  const form = within(dialog).getByLabelText("Build name").closest("form");
  if (form === null) {
    throw new TypeError("The Build name box has no form.");
  }
  fireEvent.change(within(form).getByLabelText("Build name"), { target: { value: name } });
  fireEvent.click(within(form).getByRole("button", { name: /^Save(?: As)?$/u }));
  const trimmed = name.trim();
  await within(dialog).findByRole("option", {
    name: (path) => path === trimmed || path.endsWith(`/${trimmed}`),
    selected: true,
  });
}

/** Selects the row of a saved build, or of a folder for `folder Name`. */
async function selectSaved(dialog: HTMLElement, name: string): Promise<HTMLElement> {
  const row = await within(dialog).findByRole("option", { name });
  fireEvent.click(row);
  return row;
}

/**
 * Clicks a button of the toolbar above the list, for example `Open`, when the end of the last
 * action enables it.
 */
async function clickToolbar(dialog: HTMLElement, label: string): Promise<void> {
  const [toolbar] = dialog.querySelectorAll(".builds-toolbar");
  if (!(toolbar instanceof HTMLElement)) {
    throw new TypeError("The Saved builds dialog has no toolbar.");
  }
  const button = within(toolbar).getByRole<HTMLButtonElement>("button", { name: label });
  await vi.waitFor(() => {
    expect(button.disabled).toBe(false);
  });
  fireEvent.click(button);
}

/** Selects a row and opens it with the Open button: it loads a build or opens a folder. */
async function openSaved(dialog: HTMLElement, name: string): Promise<void> {
  await selectSaved(dialog, name);
  await clickToolbar(dialog, "Open");
}

/** Deletes a saved build with the Delete button and the Delete button of the question. */
async function deleteSaved(dialog: HTMLElement, name: string): Promise<void> {
  await selectSaved(dialog, name);
  await clickToolbar(dialog, "Delete");
  const question = within(dialog).getByRole("group", { name: "Confirm Delete" });
  fireEvent.click(within(question).getByRole("button", { name: "Delete" }));
}

/** Creates a folder in the open folder with the New Folder form. */
async function newFolder(dialog: HTMLElement, name: string): Promise<void> {
  await clickToolbar(dialog, "New Folder");
  const form = within(dialog).getByRole("form", { name: "New Folder" });
  fireEvent.change(within(form).getByLabelText("Enter folder name:"), { target: { value: name } });
  fireEvent.submit(form);
  await within(dialog).findByRole("option", { name: `folder ${name.trim()}` });
}

/** Imports a build, saves its notes, and saves the build as `name`. */
async function saveBuildWithNotes(client: IpcClient, name: string): Promise<void> {
  await importBuild(POE1_XML);
  openTab("Notes");
  fireEvent.change(screen.getByLabelText("Build notes"), { target: { value: "Saved notes" } });
  await vi.waitFor(async () => {
    await expect(currentNotes(client)).resolves.toBe("Saved notes");
  });
  const dialog = await openBuilds();
  await saveAs(dialog, name);
  closeBuilds(dialog);
}

export {
  clickToolbar,
  closeBuilds,
  deleteSaved,
  newFolder,
  openBuilds,
  openSaved,
  saveAs,
  saveBuildWithNotes,
  savedPaths,
  selectSaved,
};
