// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { POE1_XML, importBuild, renderApp } from "../../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { openBuilds, saveAs } from "../test-helpers";
import type { IpcClient } from "../../../../backend/types";

function row(dialog: HTMLElement, name: string): HTMLElement {
  return within(dialog).getByLabelText(name);
}

/** The drag data of a drag start. The list reads the dragged row from its own state. */
function dragData(): { dataTransfer: { setData: (format: string, data: string) => void } } {
  return { dataTransfer: { setData: vi.fn<(format: string, data: string) => void>() } };
}

function key(target: HTMLElement, value: string, modifiers: Partial<KeyboardEventInit> = {}): void {
  fireEvent.keyDown(target, { key: value, ...modifiers });
}

async function expectBuilds(client: IpcClient, builds: readonly string[]): Promise<void> {
  await vi.waitFor(async () => {
    const list = await client.listSavedBuilds();
    expect(list.builds.map(({ path }) => path)).toStrictEqual(builds);
  });
}

/** Opens Saved builds with the saved build `A` and the folder `Acts`. */
async function openList(): Promise<{ client: IpcClient; dialog: HTMLElement }> {
  const client = await renderApp();
  await importBuild(POE1_XML);
  const dialog = await openBuilds();
  await saveAs(dialog, "A");
  fireEvent.change(within(dialog).getByLabelText("New folder name"), {
    target: { value: "Acts" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Create folder" }));
  await within(dialog).findByLabelText("folder Acts");
  return { client, dialog };
}

describe("keys and drag and drop of the saved build list", () => {
  it("moves a dragged build into a folder of the list or of the folder path", async () => {
    const { client, dialog } = await openList();
    expect(row(dialog, "A").draggable).toBe(true);
    fireEvent.dragStart(row(dialog, "A"), dragData());
    fireEvent.dragOver(row(dialog, "folder Acts"));
    fireEvent.drop(row(dialog, "folder Acts"));
    await expectBuilds(client, ["Acts/A"]);

    fireEvent.click(within(dialog).getByRole("button", { name: "Open folder Acts" }));
    fireEvent.dragStart(await within(dialog).findByLabelText("Acts/A"), dragData());
    fireEvent.drop(within(dialog).getByRole("button", { name: "All builds" }));
    await expectBuilds(client, ["A"]);
  });

  it("copies, cuts, and pastes with free names, as upstream", async () => {
    const { client, dialog } = await openList();
    key(row(dialog, "A"), "c", { ctrlKey: true });
    fireEvent.click(within(dialog).getByRole("button", { name: "Open folder Acts" }));
    key(document.body, "v", { ctrlKey: true });
    await expectBuilds(client, ["A", "Acts/A"]);

    fireEvent.click(within(dialog).getByRole("button", { name: "All builds" }));
    key(row(dialog, "A"), "x", { metaKey: true });
    expect(row(dialog, "A").dataset["cut"]).toBe("true");
    fireEvent.click(within(dialog).getByRole("button", { name: "Open folder Acts" }));
    key(document.body, "v", { ctrlKey: true });
    await expectBuilds(client, ["Acts/A", "Acts/A[2]"]);

    key(await within(dialog).findByLabelText("Acts/A"), "c", { ctrlKey: true });
    key(document.body, "v", { ctrlKey: true });
    await expect(
      within(dialog).findByRole("form", { name: "Copy Acts/A" }),
    ).resolves.toBeInstanceOf(HTMLElement);
  });

  it("does not paste a folder into itself", async () => {
    const { dialog } = await openList();
    key(row(dialog, "folder Acts"), "x", { ctrlKey: true });
    fireEvent.click(within(dialog).getByRole("button", { name: "Open folder Acts" }));
    key(document.body, "v", { ctrlKey: true });
    const alert = await within(dialog).findByRole("alert");
    expect(alert.textContent).toBe("A folder cannot be moved into itself.");
  });

  it("renames with F2, deletes with Delete, and starts a new build with Ctrl+N", async () => {
    const { dialog } = await openList();
    key(row(dialog, "A"), "F2");
    await expect(within(dialog).findByRole("form", { name: "Rename A" })).resolves.toBeInstanceOf(
      HTMLElement,
    );
    key(row(dialog, "folder Acts"), "Delete");
    expect(
      within(dialog).getByRole("button", { name: "Confirm delete folder Acts" }),
    ).toBeInstanceOf(HTMLElement);

    key(document.body, "n", { ctrlKey: true });
    await vi.waitFor(() => {
      expect(screen.queryByRole("dialog", { name: "Saved builds" })).toBeNull();
    });
    await expect(screen.findByText("Unnamed build")).resolves.toBeInstanceOf(HTMLElement);
  });
});
