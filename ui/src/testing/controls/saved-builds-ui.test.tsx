// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  POE1_XML,
  POE2_XML,
  chooseImportMode,
  createDeferred,
  currentBuild,
  currentNotes,
  importBuild,
  openTab,
  renderApp,
} from "../test-support";
import {
  closeBuilds,
  deleteSaved,
  openBuilds,
  saveAs,
  saveBuildWithNotes,
  savedPaths,
} from "../../header/modals/builds/test-helpers";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { SavedBuildList } from "../../backend/types";

describe("saved builds modal", () => {
  it("saves the active build under a trimmed name", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    const dialog = await openBuilds();
    expect(within(dialog).getByText("No saved builds.")).toBeInstanceOf(HTMLElement);

    await saveAs(dialog, "  My build ");

    expect(within(dialog).getByLabelText<HTMLInputElement>("Build name").value).toBe("My build");
    await expect(within(dialog).findByText("(active)")).resolves.toBeInstanceOf(HTMLElement);
    await expect(savedPaths(client)).resolves.toStrictEqual(["My build"]);
  });

  it("loads a saved build and clears the undo history", async () => {
    const client = await renderApp();
    await saveBuildWithNotes(client, "My build");
    fireEvent.click(screen.getByRole("button", { name: "New Build" }));
    await vi.waitFor(async () => {
      await expect(currentNotes(client)).resolves.toBe("");
    });

    const getBuildSpy = vi.spyOn(client, "getBuildView");
    const dialog = await openBuilds();
    fireEvent.click(await within(dialog).findByRole("button", { name: "Load My build" }));

    await vi.waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
    expect(getBuildSpy).not.toHaveBeenCalled();
    getBuildSpy.mockRestore();
    openTab("Import/Export Build");
    await screen.findByText('Loaded saved build "My build".');
    await expect(currentNotes(client)).resolves.toBe("Saved notes");
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Undo" }).disabled).toBe(true);
  });

  it("loads a build of the other game and switches to it", async () => {
    const client = await renderApp();
    await importBuild(POE2_XML);
    const dialog = await openBuilds();
    await saveAs(dialog, "Sorc");
    closeBuilds(dialog);
    chooseImportMode("new");
    await importBuild(POE1_XML);

    const reopened = await openBuilds();
    fireEvent.click(await within(reopened).findByRole("button", { name: "Load Sorc" }));

    await screen.findByRole("button", { name: "PoE 2", pressed: true });
    const build = await currentBuild(client);
    expect(build.game).toBe("poe2");
  });

  it("shows the error of a rejected name and keeps the dialog open", async () => {
    await renderApp();
    await importBuild(POE1_XML);
    const dialog = await openBuilds();
    fireEvent.change(within(dialog).getByLabelText("Build name"), { target: { value: "ev?il" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));

    const alert = await within(dialog).findByRole("alert");

    expect(alert.textContent).toContain("build name");
    expect(within(dialog).getByText("No saved builds.")).toBeInstanceOf(HTMLElement);
  });

  it("enables Save for the startup build, and closes with Escape", async () => {
    await renderApp();
    const dialog = await openBuilds();
    fireEvent.change(within(dialog).getByLabelText("Build name"), { target: { value: "x" } });
    expect(within(dialog).getByRole<HTMLButtonElement>("button", { name: "Save" }).disabled).toBe(
      false,
    );

    fireEvent.keyDown(document, { key: "Escape" });

    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("disables Save without a name", async () => {
    await renderApp();
    await importBuild(POE1_XML);
    const dialog = await openBuilds();
    const save = within(dialog).getByRole<HTMLButtonElement>("button", { name: "Save" });
    expect(save.disabled).toBe(true);

    fireEvent.change(within(dialog).getByLabelText("Build name"), { target: { value: "x" } });

    expect(save.disabled).toBe(false);
  });
});

describe("saved builds modal failures and races", () => {
  it("keeps the dialog open and shows the error of a failed load", async () => {
    const client = await renderApp();
    await saveBuildWithNotes(client, "My build");
    vi.spyOn(client, "loadSavedBuild").mockRejectedValue(new Error("corrupt build file"));
    const dialog = await openBuilds();

    fireEvent.click(await within(dialog).findByRole("button", { name: "Load My build" }));

    const alert = await within(dialog).findByRole("alert");
    expect(alert.textContent).toContain("corrupt build file");
    expect(screen.getByRole("dialog", { name: "Saved builds" })).toBe(dialog);
    expect(screen.getAllByRole("alert")).toHaveLength(1);
  });

  it("disables the actions while a request runs", async () => {
    const client = await renderApp();
    await saveBuildWithNotes(client, "My build");
    const gate = createDeferred<string>();
    const remove = client.deleteSaved.bind(client);
    vi.spyOn(client, "deleteSaved").mockImplementation(async (...args) => {
      await gate.promise;
      return remove(...args);
    });
    const dialog = await openBuilds();
    const load = await within(dialog).findByRole<HTMLButtonElement>("button", {
      name: "Load My build",
    });

    await deleteSaved(dialog, "My build");

    await vi.waitFor(() => {
      expect(load.disabled).toBe(true);
    });
    gate.resolve("go");
    await within(dialog).findByText("No saved builds.");
  });

  it("ignores a list answer that is older than a save", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    const list = createDeferred<SavedBuildList>();
    vi.spyOn(client, "listSavedBuilds").mockImplementation(async () => list.promise);
    const dialog = await openBuilds();

    await saveAs(dialog, "Fresh");
    list.resolve({ builds: [], folders: [] });

    await vi.waitFor(() => {
      expect(within(dialog).getByText("Fresh")).toBeInstanceOf(HTMLElement);
    });
    expect(within(dialog).queryByText("No saved builds.")).toBeNull();
  });
});
