// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { POE1_XML, currentBuild, importBuild, renderApp } from "../../../testing/test-support";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  clickToolbar,
  newFolder,
  openBuilds,
  openSaved,
  saveAs,
  selectSaved,
} from "./test-helpers";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../../backend/types";

async function click(dialog: HTMLElement, name: string): Promise<void> {
  fireEvent.click(await within(dialog).findByRole("button", { name }));
}

function fill(scope: HTMLElement, label: string, value: string): void {
  fireEvent.change(within(scope).getByLabelText(label), { target: { value } });
}

type FormAction = "Copy" | "Rename";

/** The word of a row in the title and in the name label of its form. */
function kindOf(row: string): { readonly title: string; readonly label: string } {
  if (row.startsWith("folder ")) {
    return { label: "folder", title: "Folder" };
  }
  return { label: "build", title: "Build" };
}

/** The form of Copy or Rename of the row `row`: a build path, or `folder Path` for a folder. */
async function openForm(
  dialog: HTMLElement,
  action: FormAction,
  row: string,
): Promise<HTMLElement> {
  await selectSaved(dialog, row);
  await clickToolbar(dialog, action);
  return within(dialog).findByRole("form", { name: `${action} ${kindOf(row).title}` });
}

/** Renames or copies an entry with the form that the toolbar opens. */
async function submitForm(
  dialog: HTMLElement,
  [action, row]: readonly [FormAction, string],
  entry: { readonly name?: string; readonly folder?: string },
): Promise<void> {
  const form = await openForm(dialog, action, row);
  if (entry.name !== undefined) {
    fill(form, `Enter the new name for this ${kindOf(row).label}:`, entry.name);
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
  return { client, dialog };
}

afterEach(() => {
  localStorage.clear();
});

describe("saved build folders", () => {
  it("creates a folder, opens it, and saves a build in it", async () => {
    const { client, dialog } = await openWithBuild();
    await newFolder(dialog, " Boss ");
    expect(within(dialog).getByRole("option", { name: "folder Boss" }).textContent).toBe(">> Boss");
    await openSaved(dialog, "folder Boss");
    expect(within(dialog).getByText("No saved builds.")).toBeInstanceOf(HTMLElement);
    await saveAs(dialog, "Uber");
    await expectPaths(client, ["A", "Boss/Uber"], ["Boss"]);
    expect(screen.getByTitle("Boss/Uber").textContent).toBe("Uber");

    await click(dialog, "Builds");
    expect(within(dialog).queryByText("Uber")).toBeNull();
    fill(dialog, "Search", "uber");
    expect(within(dialog).getByText("Boss/Uber")).toBeInstanceOf(HTMLElement);
  });

  it("opens in the folder of the active build", async () => {
    const { dialog } = await openWithBuild();
    await newFolder(dialog, "Boss");
    await submitForm(dialog, ["Rename", "A"], { folder: "Boss" });
    await vi.waitFor(() => {
      expect(screen.getByTitle("Boss/A")).toBeInstanceOf(HTMLElement);
    });
    await click(dialog, "Close");
    const reopened = await openBuilds();
    const row = await within(reopened).findByRole("option", { name: "Boss/A", selected: true });
    expect(row.textContent).toBe("ALevel 90 Juggernaut");
  });

  it("renames, moves, and copies folders with their builds", async () => {
    const { client, dialog } = await openWithBuild();
    await newFolder(dialog, "Boss");
    await newFolder(dialog, "Other");
    await submitForm(dialog, ["Copy", "A"], { folder: "Boss", name: "B" });
    await expectPaths(client, ["A", "Boss/B"], ["Boss", "Other"]);
    await submitForm(dialog, ["Copy", "folder Boss"], { name: "Twin" });
    await expectPaths(client, ["A", "Boss/B", "Twin/B"], ["Boss", "Other", "Twin"]);
    await submitForm(dialog, ["Rename", "folder Boss"], { folder: "Other", name: "Moved" });
    await expectPaths(client, ["A", "Other/Moved/B", "Twin/B"], ["Other", "Other/Moved", "Twin"]);
    expect(within(dialog).queryByRole("alert")).toBeNull();
  });

  it("asks before it deletes a folder", async () => {
    const { client, dialog } = await openWithBuild();
    await newFolder(dialog, "Boss");
    await submitForm(dialog, ["Copy", "A"], { folder: "Boss" });
    await expectPaths(client, ["A", "Boss/A"], ["Boss"]);
    await selectSaved(dialog, "folder Boss");
    await clickToolbar(dialog, "Delete");
    const question = within(dialog).getByRole("group", { name: "Confirm Folder Delete" });
    expect(question.querySelector("p")?.innerHTML).toBe(
      "The folder is not empty.<br>Are you sure you want to delete folder:<br>Boss<br>This cannot be undone.",
    );
    fireEvent.click(within(question).getByRole("button", { name: "Cancel" }));
    await expectPaths(client, ["A", "Boss/A"], ["Boss"]);

    await clickToolbar(dialog, "Delete");
    const asked = within(dialog).getByRole("group", { name: "Confirm Folder Delete" });
    fireEvent.click(within(asked).getByRole("button", { name: "Delete" }));
    await expectPaths(client, ["A"], []);
  });

  it("deletes an empty folder without the question", async () => {
    const { client, dialog } = await openWithBuild();
    await newFolder(dialog, "Boss");
    await newFolder(dialog, "Other");
    await submitForm(dialog, ["Rename", "folder Other"], { folder: "Boss" });
    await expectPaths(client, ["A"], ["Boss", "Boss/Other"]);
    await selectSaved(dialog, "folder Boss");
    await clickToolbar(dialog, "Delete");
    const question = within(dialog).getByRole("group", { name: "Confirm Folder Delete" });
    fireEvent.click(within(question).getByRole("button", { name: "Cancel" }));

    await openSaved(dialog, "folder Boss");
    await selectSaved(dialog, "folder Boss/Other");
    await clickToolbar(dialog, "Delete");
    await expectPaths(client, ["A"], ["Boss"]);
    expect(within(dialog).queryByRole("group", { name: "Confirm Folder Delete" })).toBeNull();
  });

  it("names a build of another folder without its folder in the question", async () => {
    const { dialog } = await openWithBuild();
    await newFolder(dialog, "Boss");
    await submitForm(dialog, ["Copy", "A"], { folder: "Boss", name: "Uber" });
    fill(dialog, "Search", "uber");
    await selectSaved(dialog, "Boss/Uber");
    await clickToolbar(dialog, "Delete");
    const question = within(dialog).getByRole("group", { name: "Confirm Delete" });
    expect(question.querySelector("p")?.innerHTML).toBe(
      "Are you sure you want to delete build:<br>Uber<br>This cannot be undone.",
    );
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
    await clickToolbar(dialog, "New Folder");
    const form = within(dialog).getByRole("form", { name: "New Folder" });
    const folderControl = { button: "Create", field: "Enter folder name:" };
    expect(typed(form, folderControl, "a/b")).toStrictEqual(BLOCKED);
    expect(typed(form, folderControl, "ab")).toStrictEqual(ALLOWED);
    await expectPaths(client, ["A"]);
  });

  it.each(["Rename", "Copy"] as const)("cannot be the new name of %s", async (action) => {
    const { client, dialog } = await openWithBuild();
    const form = await openForm(dialog, action, "A");
    const control = { button: "Save", field: "Enter the new name for this build:" };
    expect(typed(form, control, "foo/b")).toStrictEqual(BLOCKED);
    expect(typed(form, control, "foo")).toStrictEqual(ALLOWED);
    await expectPaths(client, ["A"]);
  });
});

describe("rename and copy of saved builds", () => {
  it("the active build follows a rename, and a copy does not change it", async () => {
    const { client, dialog } = await openWithBuild();
    await submitForm(dialog, ["Rename", "A"], { name: "B" });
    await expectPaths(client, ["B"]);
    await within(dialog).findByRole("option", { name: "B", selected: true });
    const renamed = await currentBuild(client);
    expect([renamed.active_build_name, renamed.is_dirty]).toStrictEqual(["B", false]);

    await submitForm(dialog, ["Copy", "B"], { name: "C" });
    await expectPaths(client, ["B", "C"]);
    const copied = await currentBuild(client);
    expect(copied.active_build_name).toBe("B");
  });

  it("keeps the loadout presets of a renamed build and of a renamed folder", async () => {
    const { client, dialog } = await openWithBuild();
    const presets = '[{"config_set":1,"item_set":1,"name":"Boss","skill_set":1,"tree_spec":1}]';
    localStorage.setItem(presetKey("A"), presets);
    await submitForm(dialog, ["Rename", "A"], { name: "B" });
    await expectPaths(client, ["B"]);
    await newFolder(dialog, "Old");
    await submitForm(dialog, ["Rename", "B"], { folder: "Old" });
    await expectPaths(client, ["Old/B"], ["Old"]);
    await submitForm(dialog, ["Rename", "folder Old"], { name: "New" });
    await expectPaths(client, ["New/B"], ["New"]);
    await vi.waitFor(() => {
      expect(presetKeys()).toStrictEqual([presetKey("New/B")]);
    });
    expect(localStorage.getItem(presetKey("New/B"))).toBe(presets);
  });

  it("does not replace another build and keeps the form open", async () => {
    const { client, dialog } = await openWithBuild();
    await submitForm(dialog, ["Copy", "A"], { name: "B" });
    await expectPaths(client, ["A", "B"]);
    await submitForm(dialog, ["Rename", "B"], { name: "A" });
    const alert = await within(dialog).findByRole("alert");
    expect(alert.textContent).toContain("'A' already exists");
    const form = within(dialog).getByRole("form", { name: "Rename Build" });
    await expectPaths(client, ["A", "B"]);
    fireEvent.click(within(form).getByRole("button", { name: "Cancel" }));
    expect(within(dialog).queryByRole("form", { name: "Rename Build" })).toBeNull();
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
    expect(save.disabled).toBe(true);

    expect(within(dialog).getByRole("button", { name: "Save" })).toBeInstanceOf(HTMLElement);
    fill(dialog, "Build name", "B");
    await click(dialog, "Save As");
    await expectPaths(client, ["A", "B"]);
    const build = await currentBuild(client);
    expect(build.active_build_name).toBe("B");
  });
});
