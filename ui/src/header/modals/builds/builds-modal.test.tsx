// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import {
  POE1_XML,
  currentBuild,
  importBuild,
  openTab,
  renderApp,
} from "../../../testing/test-support";
import { clickToolbar, openBuilds, saveAs, selectSaved } from "./test-helpers";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, waitFor, within } from "@testing-library/react";

function button(scope: HTMLElement, name: string): HTMLButtonElement {
  return within(scope).getByRole<HTMLButtonElement>("button", { name });
}

function question(dialog: HTMLElement): HTMLElement | null {
  return within(dialog).queryByRole("group", { name: "Confirm Delete" });
}

/** Opens Saved builds with two saved builds, `A` and `B`. `B` is active and selected. */
async function openTwoSaved(): Promise<HTMLElement> {
  await renderApp();
  await importBuild(POE1_XML);
  const dialog = await openBuilds();
  await saveAs(dialog, "A");
  await saveAs(dialog, "B");
  return dialog;
}

describe("saved build delete question", () => {
  it("moves the focus to Cancel, and Cancel keeps the build and focuses its row", async () => {
    const dialog = await openTwoSaved();
    const row = await selectSaved(dialog, "A");
    await clickToolbar(dialog, "Delete");
    const asked = within(dialog).getByRole("group", { name: "Confirm Delete" });
    expect(asked.textContent).toContain("A");
    expect(document.activeElement).toBe(button(asked, "Cancel"));

    fireEvent.click(button(asked, "Cancel"));
    expect(question(dialog)).toBeNull();
    expect(document.activeElement).toBe(row);
    expect(within(dialog).getByRole("option", { name: "A" })).toBeInstanceOf(HTMLElement);
  });

  it("ends when another row is selected, on Save, and on reopen", async () => {
    const dialog = await openTwoSaved();
    await selectSaved(dialog, "A");
    await clickToolbar(dialog, "Delete");
    await selectSaved(dialog, "B");
    expect(question(dialog)).toBeNull();

    await clickToolbar(dialog, "Delete");
    await saveAs(dialog, "C");
    expect(question(dialog)).toBeNull();

    await clickToolbar(dialog, "Delete");
    fireEvent.click(button(dialog, "Close"));
    const reopened = await openBuilds();
    await within(reopened).findByRole("option", { name: "C", selected: true });
    expect(question(reopened)).toBeNull();
  });

  it("runs one save for a double submit before the re-render", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    const save = vi.spyOn(client, "saveBuild");
    const dialog = await openBuilds();
    const name = within(dialog).getByLabelText("Build name");
    fireEvent.change(name, { target: { value: "D" } });
    fireEvent.submit(name);
    fireEvent.submit(name);

    await within(dialog).findByRole("option", { name: "D" });
    expect(save.mock.calls).toStrictEqual([["D"]]);
  });
});

describe("saving under a name that is taken", () => {
  it("shows an error, keeps the other build, and still saves the active build", async () => {
    const dialog = await openTwoSaved();
    const name = within(dialog).getByLabelText("Build name");
    fireEvent.change(name, { target: { value: "A" } });
    fireEvent.click(within(dialog).getByRole("button", { name: /^Save(?: As)?$/u }));
    const alert = await within(dialog).findByRole("alert");
    expect(alert.textContent).toContain("'A' already exists.");
    const list = within(dialog).getByRole("listbox");
    expect(within(list).getByRole("option", { selected: true }).getAttribute("aria-label")).toBe(
      "B",
    );

    fireEvent.change(name, { target: { value: "B" } });
    fireEvent.click(within(dialog).getByRole("button", { name: /^Save(?: As)?$/u }));
    await waitFor(() => {
      expect(within(dialog).queryByRole("alert")).toBeNull();
    });
  });
});

describe("build XML files of the dialog", () => {
  it("guards Open XML file when dirty and saves an XML file without clearing dirty state", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    openTab("Notes");
    fireEvent.change(screen.getByLabelText("Build notes"), { target: { value: "Dirty note" } });
    await screen.findByText("Unsaved changes");

    const exportSpy = vi.spyOn(client, "exportBuildFile");
    fireEvent.click(button(await openBuilds(), "Save XML file…"));
    await vi.waitFor(() => {
      expect(exportSpy).toHaveBeenCalledWith("/mock/export.xml");
    });
    openTab("Import/Export");
    await screen.findByText('Exported build XML to "/mock/export.xml".');
    expect(screen.getByText("Unsaved changes")).toBeInstanceOf(HTMLElement);

    fireEvent.click(button(await openBuilds(), "Open XML file…"));
    const saveChanges = await screen.findByRole("dialog", { name: "Save changes" });
    fireEvent.click(within(saveChanges).getByRole("button", { name: "Cancel" }));
    const afterCancel = await currentBuild(client);
    expect(afterCancel.notes).toBe("Dirty note");

    fireEvent.click(button(await openBuilds(), "Open XML file…"));
    const asked = await screen.findByRole("dialog", { name: "Save changes" });
    fireEvent.click(within(asked).getByRole("button", { name: "Don't Save" }));
    await vi.waitFor(() => {
      expect(screen.queryByText("Unsaved changes")).toBeNull();
    });
  });
});
