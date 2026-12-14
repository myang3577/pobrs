// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import {
  POE1_XML,
  POE2_XML,
  chooseImportMode,
  currentNotes,
  importBuild,
  openTab,
  renderApp,
  submitImport,
} from "../../testing/test-support";
import {
  closeBuilds,
  deleteSaved,
  openBuilds,
  saveAs,
  saveBuildWithNotes,
  savedPaths,
} from "./builds/test-helpers";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { SAVE_AND_CLOSE_EVENT } from "./SaveAndClose";

async function dirtyNotes(text: string): Promise<void> {
  openTab("Notes");
  fireEvent.change(screen.getByLabelText("Build notes"), { target: { value: text } });
  await screen.findByText("Unsaved changes");
}

/** Starts a new build over a dirty build and answers the question. */
async function answerNewBuild(answer: string): Promise<void> {
  await openBuilds();
  fireEvent.keyDown(document, { ctrlKey: true, key: "n" });
  const dialog = await screen.findByRole("dialog", { name: "Save changes" });
  fireEvent.click(within(dialog).getByRole("button", { name: answer }));
}

/** Loads a saved build of a dirty build and confirms Don't Save. */
async function discardAndLoad(name: string): Promise<void> {
  const buildsDialog = await openBuilds();
  fireEvent.click(await within(buildsDialog).findByRole("button", { name: `Load ${name}` }));
  const loadDialog = await screen.findByRole("dialog", { name: "Save changes" });
  fireEvent.click(within(loadDialog).getByRole("button", { name: "Don't Save" }));
}

describe("dirty badge and unsaved-changes guard", () => {
  it("shows Unsaved changes after an edit and clears it with the saved name on Save", async () => {
    await renderApp();
    await importBuild(POE1_XML);
    expect(screen.getByText("Unnamed build")).toBeInstanceOf(HTMLElement);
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
    chooseImportMode("new");
    submitImport(POE2_XML);
    const importDialog = await screen.findByRole("dialog", { name: "Save changes" });
    expect(within(importDialog).getByText(/Alpha/u)).toBeInstanceOf(HTMLElement);
    fireEvent.click(within(importDialog).getByRole("button", { name: "Cancel" }));
    await expect(currentNotes(client)).resolves.toBe("Dirty change");

    await discardAndLoad("Alpha");
    await vi.waitFor(async () => {
      await expect(currentNotes(client)).resolves.toBe("Saved notes");
      expect(screen.queryByText("Unsaved changes")).toBeNull();
    });

    // Clean build runs Import without prompting.
    chooseImportMode("new");
    submitImport(POE2_XML);
    expect(screen.queryByRole("dialog")).toBeNull();
    await screen.findByRole("button", { name: "PoE 2", pressed: true });
  });

  it("asks before Load drops a custom modifier draft of a clean build", async () => {
    const client = await renderApp();
    await saveBuildWithNotes(client, "Alpha");
    await saveBuildWithNotes(client, "Beta");
    openTab("Configuration");
    fireEvent.change(screen.getByLabelText("Custom modifier lines"), {
      target: { value: "+5 to Strength" },
    });
    expect(screen.queryByText("Unsaved changes")).toBeNull();

    const buildsDialog = await openBuilds();
    fireEvent.click(await within(buildsDialog).findByRole("button", { name: "Load Alpha" }));
    const question = await screen.findByRole("dialog", { name: "Save changes" });
    fireEvent.click(within(question).getByRole("button", { name: "Cancel" }));
    expect(screen.getByText("Beta", { selector: ".build-name" })).toBeInstanceOf(HTMLElement);
    expect(screen.getByLabelText<HTMLTextAreaElement>("Custom modifier lines").value).toBe(
      "+5 to Strength",
    );
  });

  it("saves a named build and then runs the held action", async () => {
    const client = await renderApp();
    await saveBuildWithNotes(client, "Alpha");
    await dirtyNotes("Saved by the question");
    await answerNewBuild("Save");
    await vi.waitFor(async () => {
      await expect(currentNotes(client)).resolves.toBe("");
    });
    const view = await client.loadSavedBuild("Alpha");
    expect(view.notes).toBe("Saved by the question");
  });

  it("asks for a name before it saves an untitled build", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    await dirtyNotes("Named first");
    await answerNewBuild("Save");
    const dialog = await screen.findByRole("dialog", { name: "Saved builds" });
    await expect(currentNotes(client)).resolves.toBe("Named first");
    fireEvent.change(within(dialog).getByLabelText("Build name"), { target: { value: "New" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await vi.waitFor(async () => {
      await expect(currentNotes(client)).resolves.toBe("");
    });
    expect(screen.queryByRole("dialog")).toBeNull();
    await expect(savedPaths(client)).resolves.toStrictEqual(["New"]);
  });

  it("keeps the build when the user does not name it or the save fails", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    await dirtyNotes("Keep");
    await answerNewBuild("Save");
    const dialog = await screen.findByRole("dialog", { name: "Saved builds" });
    closeBuilds(dialog);
    await expect(currentNotes(client)).resolves.toBe("Keep");

    await client.saveBuild("Alpha");
    await dirtyNotes("Keep too");
    vi.spyOn(client, "saveBuild").mockRejectedValue(new Error("disk full"));
    await answerNewBuild("Save");
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("disk full");
    await expect(currentNotes(client)).resolves.toBe("Keep too");
  });

  it("shows the error banner when a guarded load fails after Don't Save", async () => {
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
    await deleteSaved(dialog, "Alpha");
    await within(dialog).findByText("No saved builds.");
    await expect(savedPaths(client)).resolves.toStrictEqual([]);
    closeBuilds(dialog);

    await screen.findByText("Unsaved changes");
    expect(screen.getByText("Unnamed build")).toBeInstanceOf(HTMLElement);
  });
});

describe("save before the app closes", () => {
  it("asks for a name and quits after the save", async () => {
    const client = await renderApp();
    const closeApp = vi.spyOn(client, "closeApp");
    await importBuild(POE1_XML);
    fireEvent(globalThis.window, new Event(SAVE_AND_CLOSE_EVENT));
    const dialog = await screen.findByRole("dialog", { name: "Saved builds" });
    expect(closeApp).not.toHaveBeenCalled();
    await saveAs(dialog, "Closing");
    await vi.waitFor(() => {
      expect(closeApp).toHaveBeenCalledExactlyOnceWith();
    });
    await expect(savedPaths(client)).resolves.toStrictEqual(["Closing"]);
  });
});
