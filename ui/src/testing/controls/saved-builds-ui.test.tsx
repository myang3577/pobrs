// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  POE1_XML,
  POE2_XML,
  createDeferred,
  currentBuild,
  currentNotes,
  importBuild,
  openTab,
  renderApp,
  submitImport,
} from "../test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../backend/types";

async function openBuilds(): Promise<HTMLElement> {
  fireEvent.click(screen.getByRole("button", { name: "Builds" }));
  return screen.findByRole("dialog", { name: "Saved builds" });
}

function closeBuilds(dialog: HTMLElement): void {
  fireEvent.click(within(dialog).getByRole("button", { name: "Close" }));
}

async function saveAs(dialog: HTMLElement, name: string): Promise<void> {
  fireEvent.change(within(dialog).getByLabelText("Build name"), { target: { value: name } });
  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  await within(dialog).findByText(name.trim());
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

describe("saved builds modal", () => {
  it("saves the active build under a trimmed name", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    const dialog = await openBuilds();
    expect(within(dialog).getByText("No saved builds.")).toBeInstanceOf(HTMLElement);

    await saveAs(dialog, "  My build ");

    expect(within(dialog).getByLabelText<HTMLInputElement>("Build name").value).toBe("My build");
    await expect(within(dialog).findByText("(active)")).resolves.toBeInstanceOf(HTMLElement);
    await expect(client.listSavedBuilds()).resolves.toStrictEqual(["My build"]);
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
    openTab("Import");
    await screen.findByText('Loaded saved build "My build".');
    await expect(currentNotes(client)).resolves.toBe("Saved notes");
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Undo" }).disabled).toBe(true);
  });

  it("deletes a saved build", async () => {
    const client = await renderApp();
    await saveBuildWithNotes(client, "My build");
    const dialog = await openBuilds();

    fireEvent.click(await within(dialog).findByRole("button", { name: "Delete My build" }));

    await within(dialog).findByText("No saved builds.");
    await expect(client.listSavedBuilds()).resolves.toStrictEqual([]);
  });

  it("loads a build of the other game and switches to it", async () => {
    const client = await renderApp();
    await importBuild(POE2_XML);
    const dialog = await openBuilds();
    await saveAs(dialog, "Sorc");
    closeBuilds(dialog);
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
    fireEvent.change(within(dialog).getByLabelText("Build name"), { target: { value: "../evil" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));

    const alert = await within(dialog).findByRole("alert");

    expect(alert.textContent).toContain("build name");
    expect(within(dialog).getByText("No saved builds.")).toBeInstanceOf(HTMLElement);
  });

  it("disables Save without a build, and closes with Escape", async () => {
    await renderApp();
    const dialog = await openBuilds();
    fireEvent.change(within(dialog).getByLabelText("Build name"), { target: { value: "x" } });
    expect(within(dialog).getByRole<HTMLButtonElement>("button", { name: "Save" }).disabled).toBe(
      true,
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
    const remove = client.deleteSavedBuild.bind(client);
    vi.spyOn(client, "deleteSavedBuild").mockImplementation(async (name) => {
      await gate.promise;
      return remove(name);
    });
    const dialog = await openBuilds();
    const load = await within(dialog).findByRole<HTMLButtonElement>("button", {
      name: "Load My build",
    });

    fireEvent.click(within(dialog).getByRole("button", { name: "Delete My build" }));

    await vi.waitFor(() => {
      expect(load.disabled).toBe(true);
    });
    gate.resolve("go");
    await within(dialog).findByText("No saved builds.");
  });

  it("ignores a list answer that is older than a save", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    const list = createDeferred<readonly string[]>();
    vi.spyOn(client, "listSavedBuilds").mockImplementation(async () => list.promise);
    const dialog = await openBuilds();

    await saveAs(dialog, "Fresh");
    list.resolve([]);

    await vi.waitFor(() => {
      expect(within(dialog).getByText("Fresh")).toBeInstanceOf(HTMLElement);
    });
    expect(within(dialog).queryByText("No saved builds.")).toBeNull();
  });
});

async function dirtyNotes(text: string): Promise<void> {
  openTab("Notes");
  fireEvent.change(screen.getByLabelText("Build notes"), { target: { value: text } });
  fireEvent.click(screen.getByRole("button", { name: "Save notes" }));
  await screen.findByText("Unsaved changes");
}

/** Loads a saved build of a dirty build and confirms Discard changes. */
async function discardAndLoad(name: string): Promise<void> {
  const buildsDialog = await openBuilds();
  fireEvent.click(await within(buildsDialog).findByRole("button", { name: `Load ${name}` }));
  const loadDialog = await screen.findByRole("dialog", { name: "Discard unsaved changes?" });
  fireEvent.click(within(loadDialog).getByRole("button", { name: "Discard changes" }));
}

describe("dirty badge and unsaved-changes guard", () => {
  it("shows Unsaved changes after an edit and clears it with the saved name on Save", async () => {
    await renderApp();
    await importBuild(POE1_XML);
    expect(screen.getByText("Untitled")).toBeInstanceOf(HTMLElement);
    expect(screen.queryByText("Unsaved changes")).toBeNull();

    await dirtyNotes("Draft notes");
    const dialog = await openBuilds();
    await saveAs(dialog, "League Starter");
    closeBuilds(dialog);

    await vi.waitFor(() => {
      expect(screen.queryByText("Unsaved changes")).toBeNull();
      expect(screen.getByText("League Starter", { selector: ".build-name" })).toBeInstanceOf(
        HTMLElement,
      );
    });

    const reopened = await openBuilds();
    expect(within(reopened).getByLabelText<HTMLInputElement>("Build name").value).toBe(
      "League Starter",
    );
    expect(within(reopened).getByText("(active)")).toBeInstanceOf(HTMLElement);
  });

  it("guards Import and Load saved build when dirty, supporting Cancel and Discard", async () => {
    const client = await renderApp();
    await saveBuildWithNotes(client, "Alpha");
    await dirtyNotes("Dirty change");

    // Guarded Import: Cancel keeps dirty notes, Discard replaces build.
    submitImport(POE2_XML);
    const importDialog = await screen.findByRole("dialog", { name: "Discard unsaved changes?" });
    expect(within(importDialog).getByText(/Alpha/u)).toBeInstanceOf(HTMLElement);
    fireEvent.click(within(importDialog).getByRole("button", { name: "Cancel" }));
    await expect(currentNotes(client)).resolves.toBe("Dirty change");

    await discardAndLoad("Alpha");
    await vi.waitFor(async () => {
      await expect(currentNotes(client)).resolves.toBe("Saved notes");
      expect(screen.queryByText("Unsaved changes")).toBeNull();
    });

    // Clean build runs Import without prompting.
    submitImport(POE2_XML);
    expect(screen.queryByRole("dialog")).toBeNull();
    await screen.findByRole("button", { name: "PoE 2", pressed: true });
  });

  it("shows the error banner when a guarded load fails after Discard changes", async () => {
    const client = await renderApp();
    await saveBuildWithNotes(client, "Alpha");
    await dirtyNotes("Dirty change");
    vi.spyOn(client, "loadSavedBuild").mockRejectedValue(new Error("corrupt build file"));
    await discardAndLoad("Alpha");

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("corrupt build file");
    await expect(currentNotes(client)).resolves.toBe("Dirty change");
  });

  it("marks the build unsaved when its active saved build is deleted", async () => {
    const client = await renderApp();
    await saveBuildWithNotes(client, "Alpha");
    const dialog = await openBuilds();
    fireEvent.click(await within(dialog).findByRole("button", { name: "Delete Alpha" }));
    await within(dialog).findByText("No saved builds.");
    closeBuilds(dialog);

    await screen.findByText("Unsaved changes");
    expect(screen.getByText("Untitled")).toBeInstanceOf(HTMLElement);
  });
});
