// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import { POE1_XML, importBuild, openTab, renderApp } from "../testing/test-support";
import { closeBuilds, openBuilds, saveAs } from "./modals/builds/test-helpers";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";

describe("top bar actions and Save As modal", () => {
  it("shows Current build: Unnamed build and removes non-upstream buttons", async () => {
    await renderApp();
    await importBuild(POE1_XML);
    const header = screen.getByRole("banner");

    expect(within(header).getByText("Current build:")).toBeInstanceOf(HTMLElement);
    expect(within(header).getByText("Unnamed build", { selector: ".build-name" })).toBeInstanceOf(
      HTMLElement,
    );
    expect(
      within(header).getByRole<HTMLButtonElement>("button", { name: "Save As" }).disabled,
    ).toBe(true);
    const actionLabels = [...header.querySelectorAll(".header-actions button")].map(
      (button) => button.textContent,
    );
    expect(actionLabels).toStrictEqual(["Builds", "Save", "Save As", "Undo", "Redo", "poe.ninja"]);
  });

  it("quick-saves a named build without showing a transient Saved badge", async () => {
    await renderApp();
    await importBuild(POE1_XML);
    const builds = await openBuilds();
    await saveAs(builds, "Starter");
    closeBuilds(builds);

    const header = screen.getByRole("banner");
    expect(
      within(header).getByRole<HTMLButtonElement>("button", { name: "Save As" }).disabled,
    ).toBe(false);
    openTab("Notes");
    fireEvent.change(screen.getByLabelText("Build notes"), { target: { value: "Updated" } });
    await screen.findByText("Unsaved changes");
    const saveButton = within(header).getByRole<HTMLButtonElement>("button", {
      name: "Save build",
    });
    expect(saveButton.disabled).toBe(false);
    fireEvent.click(saveButton);
    await vi.waitFor(() => {
      expect(saveButton.disabled).toBe(true);
    });
    expect(screen.queryByText("Unsaved changes")).toBeNull();
    expect(within(header).queryByText(/Saved "Starter"/u)).toBeNull();
  });

  it("saves a named build under a new name and folder through Save As", async () => {
    await renderApp();
    await importBuild(POE1_XML);
    const builds = await openBuilds();
    await saveAs(builds, "Starter");
    closeBuilds(builds);

    const header = screen.getByRole("banner");
    fireEvent.click(within(header).getByRole("button", { name: "Save As" }));
    const dialog = await screen.findByRole("dialog", { name: "Save As" });
    const nameInput = within(dialog).getByLabelText<HTMLInputElement>("Enter new build name:");
    const submit = within(dialog).getByRole<HTMLButtonElement>("button", { name: "Save" });
    await within(dialog).findByText("A build with that name already exists in this folder.");
    expect([nameInput.value, submit.disabled]).toStrictEqual(["Starter", true]);

    fireEvent.click(within(dialog).getByRole("button", { name: "New Folder..." }));
    fireEvent.change(within(dialog).getByLabelText("New folder name"), {
      target: { value: "Bossers" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Create" }));
    await within(dialog).findByText("Folder: Builds/Bossers");

    fireEvent.change(nameInput, { target: { value: "Uber" } });
    expect(submit.disabled).toBe(false);
    fireEvent.click(submit);

    await screen.findByText("Uber", { selector: ".build-name" });
    expect(screen.queryByRole("dialog", { name: "Save As" })).toBeNull();
    expect(within(header).getByTitle("Bossers/Uber")).toBeInstanceOf(HTMLElement);
  });
});
