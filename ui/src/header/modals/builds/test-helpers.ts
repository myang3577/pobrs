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

async function saveAs(dialog: HTMLElement, name: string): Promise<void> {
  fireEvent.change(within(dialog).getByLabelText("Build name"), { target: { value: name } });
  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  await within(dialog).findByText(name.trim());
}

/** Deletes a saved build with the Delete and Confirm delete buttons. */
async function deleteSaved(dialog: HTMLElement, name: string): Promise<void> {
  fireEvent.click(await within(dialog).findByRole("button", { name: `Delete ${name}` }));
  fireEvent.click(within(dialog).getByRole("button", { name: `Confirm delete ${name}` }));
}

/** Imports a build, saves its notes, and saves the build as `name`. */
async function saveBuildWithNotes(client: IpcClient, name: string): Promise<void> {
  await importBuild(POE1_XML);
  openTab("Notes");
  fireEvent.change(screen.getByLabelText("Build notes"), { target: { value: "Saved notes" } });
  fireEvent.click(screen.getByRole("button", { name: "Save notes" }));
  await vi.waitFor(async () => {
    await expect(currentNotes(client)).resolves.toBe("Saved notes");
  });
  const dialog = await openBuilds();
  await saveAs(dialog, name);
  closeBuilds(dialog);
}

export { closeBuilds, deleteSaved, openBuilds, saveAs, saveBuildWithNotes, savedPaths };
