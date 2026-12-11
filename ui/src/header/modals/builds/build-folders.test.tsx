// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { POE1_XML, currentBuild, importBuild, renderApp } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { openBuilds, saveAs } from "./test-helpers";
import type { IpcClient } from "../../../backend/types";

async function click(dialog: HTMLElement, name: string): Promise<void> {
  fireEvent.click(await within(dialog).findByRole("button", { name }));
}

function fill(scope: HTMLElement, label: string, value: string): void {
  fireEvent.change(within(scope).getByLabelText(label), { target: { value } });
}

async function newFolder(dialog: HTMLElement, name: string): Promise<void> {
  fill(dialog, "New folder name", name);
  await click(dialog, "Create folder");
  await within(dialog).findByText(name.trim());
}

/** Renames or copies an entry with the form of its row. */
async function submitForm(
  dialog: HTMLElement,
  title: string,
  entry: { readonly name?: string; readonly folder?: string },
): Promise<void> {
  await click(dialog, title);
  const form = await within(dialog).findByRole("form", { name: title });
  if (entry.name !== undefined) {
    fill(form, "New name", entry.name);
  }
  if (entry.folder !== undefined) {
    fill(form, "Folder", entry.folder);
  }
  fireEvent.submit(form);
}

async function expectPaths(
  client: IpcClient,
  builds: readonly string[],
  folders: readonly string[] = [],
): Promise<void> {
  await vi.waitFor(async () => {
    const list = await client.listSavedBuilds();
    expect(list.builds.map(({ path }) => path)).toStrictEqual(builds);
    expect(list.folders.map(({ path }) => path)).toStrictEqual(folders);
  });
}

/** Opens Saved builds with the saved build `A`, which is active. */
async function openWithBuild(): Promise<{ client: IpcClient; dialog: HTMLElement }> {
  const client = await renderApp();
  await importBuild(POE1_XML);
  const dialog = await openBuilds();
  await saveAs(dialog, "A");
  await within(dialog).findByText("(active)");
  return { client, dialog };
}

describe("saved build folders", () => {
  it("creates a folder, opens it, and saves a build in it", async () => {
    const { client, dialog } = await openWithBuild();
    await newFolder(dialog, " Boss ");
    await click(dialog, "Open folder Boss");
    expect(within(dialog).getByText("No saved builds.")).toBeInstanceOf(HTMLElement);
    await saveAs(dialog, "Uber");
    await expectPaths(client, ["A", "Boss/Uber"], ["Boss"]);
    await within(dialog).findByText("(active)");
    expect(screen.getByTitle("Boss/Uber").textContent).toBe("Uber");

    await click(dialog, "All builds");
    expect(within(dialog).queryByText("Uber")).toBeNull();
    fill(dialog, "Search builds", "uber");
    expect(within(dialog).getByText("Boss/Uber")).toBeInstanceOf(HTMLElement);
  });

  it("opens in the folder of the active build", async () => {
    const { dialog } = await openWithBuild();
    await newFolder(dialog, "Boss");
    await submitForm(dialog, "Rename A", { folder: "Boss" });
    await vi.waitFor(() => {
      expect(screen.getByTitle("Boss/A")).toBeInstanceOf(HTMLElement);
    });
    await click(dialog, "Close");
    const reopened = await openBuilds();
    await within(reopened).findByText("(active)");
    expect(within(reopened).getByRole("button", { name: "Load Boss/A" })).toBeInstanceOf(
      HTMLElement,
    );
  });

  it("renames, moves, and copies folders with their builds", async () => {
    const { client, dialog } = await openWithBuild();
    await newFolder(dialog, "Boss");
    await newFolder(dialog, "Other");
    await submitForm(dialog, "Copy A", { folder: "Boss", name: "B" });
    await expectPaths(client, ["A", "Boss/B"], ["Boss", "Other"]);
    await submitForm(dialog, "Copy folder Boss", { name: "Twin" });
    await expectPaths(client, ["A", "Boss/B", "Twin/B"], ["Boss", "Other", "Twin"]);
    await submitForm(dialog, "Rename folder Boss", { folder: "Other", name: "Moved" });
    await expectPaths(client, ["A", "Other/Moved/B", "Twin/B"], ["Other", "Other/Moved", "Twin"]);
    expect(within(dialog).queryByRole("alert")).toBeNull();
  });

  it("asks before it deletes a folder", async () => {
    const { client, dialog } = await openWithBuild();
    await newFolder(dialog, "Boss");
    await submitForm(dialog, "Copy A", { folder: "Boss" });
    await expectPaths(client, ["A", "Boss/A"], ["Boss"]);
    await click(dialog, "Delete folder Boss");
    expect(within(dialog).getByText(/and all builds in it/u)).toBeInstanceOf(HTMLElement);
    await click(dialog, "Cancel delete folder Boss");
    await expectPaths(client, ["A", "Boss/A"], ["Boss"]);

    await click(dialog, "Delete folder Boss");
    await click(dialog, "Confirm delete folder Boss");
    await expectPaths(client, ["A"], []);
  });
});

describe("rename and copy of saved builds", () => {
  it("the active build follows a rename, and a copy does not change it", async () => {
    const { client, dialog } = await openWithBuild();
    await submitForm(dialog, "Rename A", { name: "B" });
    await expectPaths(client, ["B"]);
    const renamed = await currentBuild(client);
    expect([renamed.active_build_name, renamed.is_dirty]).toStrictEqual(["B", false]);

    await submitForm(dialog, "Copy B", { name: "C" });
    await expectPaths(client, ["B", "C"]);
    const copied = await currentBuild(client);
    expect(copied.active_build_name).toBe("B");
  });

  it("does not replace another build and keeps the form open", async () => {
    const { client, dialog } = await openWithBuild();
    await submitForm(dialog, "Copy A", { name: "B" });
    await expectPaths(client, ["A", "B"]);
    await submitForm(dialog, "Rename B", { name: "A" });
    const alert = await within(dialog).findByRole("alert");
    expect(alert.textContent).toContain("'A' already exists");
    expect(within(dialog).getByRole("form", { name: "Rename B" })).toBeInstanceOf(HTMLElement);
    await expectPaths(client, ["A", "B"]);
    await click(dialog, "Cancel");
    expect(within(dialog).queryByRole("form", { name: "Rename B" })).toBeNull();
  });
});

describe("header save buttons", () => {
  it("save and save as follow the saved state of the build", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    const save = screen.getByRole<HTMLButtonElement>("button", { name: "Save build" });
    const saveCopy = screen.getByRole<HTMLButtonElement>("button", { name: "Save build as" });
    expect([save.disabled, saveCopy.disabled]).toStrictEqual([false, true]);

    fireEvent.click(save);
    const dialog = await screen.findByRole("dialog", { name: "Saved builds" });
    await saveAs(dialog, "A");
    await within(dialog).findByText("(active)");
    expect([save.disabled, saveCopy.disabled]).toStrictEqual([true, false]);
    await click(dialog, "Close");

    fireEvent.click(saveCopy);
    await saveAs(await screen.findByRole("dialog", { name: "Saved builds" }), "B");
    await expectPaths(client, ["A", "B"]);
  });
});
