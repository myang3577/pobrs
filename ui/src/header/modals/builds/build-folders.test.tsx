// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { POE1_XML, currentBuild, importBuild, renderApp } from "../../../testing/test-support";
import { afterEach, describe, expect, it, vi } from "vitest";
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

function presetKey(path: string): string {
  return `pobrs.loadoutPresets.poe1.saved.${path}`;
}

function presetKeys(): readonly string[] {
  return Object.keys(localStorage);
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

afterEach(() => {
  localStorage.clear();
});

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

interface Control {
  readonly field: string;
  readonly button: string;
}

/** The hint and the state of the button after the user types `name`. */
function typed(scope: HTMLElement, control: Control, name: string): unknown {
  const { field, button } = control;
  fill(scope, field, name);
  return {
    disabled: within(scope).getByRole<HTMLButtonElement>("button", { name: button }).disabled,
    hint: within(scope).queryByRole("note")?.textContent,
  };
}

const BLOCKED = { disabled: true, hint: "A name cannot contain /. Choose the folder in the list." };
const ALLOWED = { disabled: false, hint: undefined };

describe("a name with the separator of paths", () => {
  it("cannot be saved or made a folder", async () => {
    const { client, dialog } = await openWithBuild();
    expect(typed(dialog, { button: "Save As", field: "Build name" }, "foo/b")).toStrictEqual(
      BLOCKED,
    );
    expect(typed(dialog, { button: "Save As", field: "Build name" }, "foo")).toStrictEqual(ALLOWED);
    expect(
      typed(dialog, { button: "Create folder", field: "New folder name" }, "a/b"),
    ).toStrictEqual(BLOCKED);
    expect(
      typed(dialog, { button: "Create folder", field: "New folder name" }, "ab"),
    ).toStrictEqual(ALLOWED);
    await expectPaths(client, ["A"]);
  });

  it.each(["Rename", "Copy"])("cannot be the new name of %s", async (action) => {
    const { client, dialog } = await openWithBuild();
    await click(dialog, `${action} A`);
    const form = await within(dialog).findByRole("form", { name: `${action} A` });
    expect(typed(form, { button: action, field: "New name" }, "foo/b")).toStrictEqual(BLOCKED);
    expect(typed(form, { button: action, field: "New name" }, "foo")).toStrictEqual(ALLOWED);
    await expectPaths(client, ["A"]);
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

  it("keeps the loadout presets of a renamed build and of a renamed folder", async () => {
    const { client, dialog } = await openWithBuild();
    const presets = '[{"config_set":1,"item_set":1,"name":"Boss","skill_set":1,"tree_spec":1}]';
    localStorage.setItem(presetKey("A"), presets);
    await submitForm(dialog, "Rename A", { name: "B" });
    await expectPaths(client, ["B"]);
    await newFolder(dialog, "Old");
    await submitForm(dialog, "Rename B", { folder: "Old" });
    await expectPaths(client, ["Old/B"], ["Old"]);
    await submitForm(dialog, "Rename folder Old", { name: "New" });
    await expectPaths(client, ["New/B"], ["New"]);
    await vi.waitFor(() => {
      expect(presetKeys()).toStrictEqual([presetKey("New/B")]);
    });
    expect(localStorage.getItem(presetKey("New/B"))).toBe(presets);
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

describe("saving from the header", () => {
  it("saves a named build at once and offers Save As for another name", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    const save = screen.getByRole<HTMLButtonElement>("button", { name: "Save build" });
    fireEvent.click(save);
    const dialog = await screen.findByRole("dialog", { name: "Saved builds" });
    await saveAs(dialog, "A");
    await within(dialog).findByText("(active)");
    expect(save.disabled).toBe(true);

    expect(within(dialog).getByRole("button", { name: "Save" })).toBeInstanceOf(HTMLElement);
    fill(dialog, "Build name", "B");
    await click(dialog, "Save As");
    await expectPaths(client, ["A", "B"]);
    const build = await currentBuild(client);
    expect(build.active_build_name).toBe("B");
  });
});
