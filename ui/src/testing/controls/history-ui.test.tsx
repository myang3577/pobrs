// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { POE1_XML, currentNotes, importBuild, openTab, renderApp } from "../test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen } from "@testing-library/react";
import type { IpcClient } from "../../backend/types";

function button(name: string): HTMLButtonElement {
  return screen.getByRole<HTMLButtonElement>("button", { name });
}

/** Saves notes in the Notes tab. */
async function saveNotes(text: string): Promise<void> {
  openTab("Notes");
  fireEvent.change(screen.getByLabelText("Build notes"), { target: { value: text } });
  fireEvent.click(button("Save notes"));
  await vi.waitFor(() => {
    expect(button("Undo").disabled).toBe(false);
  });
}

/** Presses a shortcut. Waits until the build has the notes, and the button is enabled. */
async function pressShortcut(
  client: IpcClient,
  init: KeyboardEventInit,
  expected: { readonly notes: string; readonly enabled: "Undo" | "Redo" },
): Promise<void> {
  fireEvent.keyDown(document.body, init);
  await vi.waitFor(async () => {
    await expect(currentNotes(client)).resolves.toBe(expected.notes);
    expect(button(expected.enabled).disabled).toBe(false);
  });
}

describe("undo and redo buttons", () => {
  it("are disabled without a build and without history", async () => {
    await renderApp();
    expect(button("Undo").disabled).toBe(true);
    expect(button("Redo").disabled).toBe(true);

    await importBuild(POE1_XML);
    expect(button("Undo").disabled).toBe(true);
    expect(button("Redo").disabled).toBe(true);
  });

  it("undo and redo an edit", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    const original = await currentNotes(client);
    await saveNotes("First");

    fireEvent.click(button("Undo"));
    await vi.waitFor(async () => {
      await expect(currentNotes(client)).resolves.toBe(original);
      expect(button("Redo").disabled).toBe(false);
      expect(button("Undo").disabled).toBe(true);
    });

    fireEvent.click(button("Redo"));
    await vi.waitFor(async () => {
      await expect(currentNotes(client)).resolves.toBe("First");
      expect(button("Redo").disabled).toBe(true);
      expect(button("Undo").disabled).toBe(false);
    });
  });
});

describe("undo and redo shortcuts", () => {
  it("use Ctrl+Z, Ctrl+Shift+Z, Cmd+Z, and Ctrl+Y outside of text fields", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    const original = await currentNotes(client);
    await saveNotes("First");

    await pressShortcut(client, { ctrlKey: true, key: "z" }, { enabled: "Redo", notes: original });
    await pressShortcut(
      client,
      { ctrlKey: true, key: "Z", shiftKey: true },
      { enabled: "Undo", notes: "First" },
    );
    await pressShortcut(client, { key: "z", metaKey: true }, { enabled: "Redo", notes: original });
    await pressShortcut(client, { ctrlKey: true, key: "y" }, { enabled: "Undo", notes: "First" });

    expect(button("Redo").disabled).toBe(true);
  });

  it("leave Ctrl+Z to native editing in a text area, input, and select box", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    await saveNotes("First");
    const undo = vi.spyOn(client, "undoBuild");

    const fields = [
      screen.getByLabelText("Build notes"),
      screen.getByLabelText("Character level"),
      screen.getByLabelText("Character class"),
    ];
    const prevented = fields.map((field) => {
      const event = new KeyboardEvent("keydown", {
        bubbles: true,
        cancelable: true,
        ctrlKey: true,
        key: "z",
      });
      field.dispatchEvent(event);
      return event.defaultPrevented;
    });

    expect(prevented).toStrictEqual([false, false, false]);
    expect(undo).not.toHaveBeenCalled();
  });

  it("do nothing when there is nothing to undo or redo", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    const undo = vi.spyOn(client, "undoBuild");
    const redo = vi.spyOn(client, "redoBuild");

    fireEvent.keyDown(document.body, { ctrlKey: true, key: "z" });
    fireEvent.keyDown(document.body, { ctrlKey: true, key: "y" });

    expect(undo).not.toHaveBeenCalled();
    expect(redo).not.toHaveBeenCalled();
  });
});
