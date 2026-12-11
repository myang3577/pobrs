// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import { POE1_XML, importBuild, renderApp } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, waitFor, within } from "@testing-library/react";
import { openBuilds } from "./test-helpers";

function button(dialog: HTMLElement, name: string): HTMLButtonElement {
  return within(dialog).getByRole<HTMLButtonElement>("button", { name });
}

/** The button of the save form. It says Save As for another name than the active one. */
function saveButton(dialog: HTMLElement): HTMLElement {
  return within(dialog).getByRole("button", { name: /^Save/u });
}

async function saveNamed(dialog: HTMLElement, name: string): Promise<void> {
  fireEvent.change(within(dialog).getByLabelText("Build name"), { target: { value: name } });
  fireEvent.click(saveButton(dialog));
  await within(dialog).findByRole("button", { name: `Delete ${name}` });
}

/** Opens Saved builds with two saved builds, `A` and `B`. */
async function openTwoSaved(): Promise<HTMLElement> {
  await renderApp();
  await importBuild(POE1_XML);
  const dialog = await openBuilds();
  await saveNamed(dialog, "A");
  await saveNamed(dialog, "B");
  return dialog;
}

describe("saved build delete confirmation", () => {
  it("moves the focus to Cancel, and Cancel keeps the build", async () => {
    const dialog = await openTwoSaved();
    fireEvent.click(button(dialog, "Delete A"));
    expect(document.activeElement).toBe(button(dialog, "Cancel delete A"));

    fireEvent.click(button(dialog, "Cancel delete A"));
    expect(document.activeElement).toBe(button(dialog, "Delete A"));
    expect(within(dialog).getByText("A")).toBeInstanceOf(HTMLElement);
    expect(within(dialog).queryByRole("button", { name: "Confirm delete A" })).toBeNull();
  });

  it("confirms one row at a time and resets on Save and on reopen", async () => {
    const dialog = await openTwoSaved();
    fireEvent.click(button(dialog, "Delete A"));
    fireEvent.click(button(dialog, "Delete B"));
    expect(within(dialog).queryByRole("button", { name: "Confirm delete A" })).toBeNull();
    expect(button(dialog, "Confirm delete B")).toBeInstanceOf(HTMLButtonElement);

    await saveNamed(dialog, "C");
    expect(within(dialog).queryByRole("button", { name: "Confirm delete B" })).toBeNull();

    fireEvent.click(button(dialog, "Delete C"));
    fireEvent.click(button(dialog, "Close"));
    const reopened = await openBuilds();
    await within(reopened).findByRole("button", { name: "Delete C" });
    expect(within(reopened).queryByRole("button", { name: "Confirm delete C" })).toBeNull();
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

    await within(dialog).findByRole("button", { name: "Delete D" });
    expect(save.mock.calls).toStrictEqual([["D"]]);
  });
});

describe("saving under a name that is taken", () => {
  it("shows an error, keeps the other build, and still saves the active build", async () => {
    const dialog = await openTwoSaved();
    const name = within(dialog).getByLabelText("Build name");
    fireEvent.change(name, { target: { value: "A" } });
    fireEvent.click(saveButton(dialog));
    const alert = await within(dialog).findByRole("alert");
    expect(alert.textContent).toContain("'A' already exists.");
    expect(within(dialog).getByText("(active)").closest("li")?.textContent).toContain("B");

    fireEvent.change(name, { target: { value: "B" } });
    fireEvent.click(saveButton(dialog));
    await waitFor(() => {
      expect(within(dialog).queryByRole("alert")).toBeNull();
    });
  });
});
