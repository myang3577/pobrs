// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  POE1_XML,
  POE2_XML,
  currentBuild,
  currentNotes,
  importBuild,
  openTab,
  renderApp,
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

    expect(within(dialog).getByLabelText<HTMLInputElement>("Build name").value).toBe("");
    await expect(client.listSavedBuilds()).resolves.toStrictEqual(["My build"]);
  });

  it("loads a saved build and clears the undo history", async () => {
    const client = await renderApp();
    await saveBuildWithNotes(client, "My build");
    fireEvent.click(screen.getByRole("button", { name: "New Build" }));
    await vi.waitFor(async () => {
      await expect(currentNotes(client)).resolves.toBe("");
    });

    const dialog = await openBuilds();
    fireEvent.click(await within(dialog).findByRole("button", { name: "Load My build" }));

    await vi.waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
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
