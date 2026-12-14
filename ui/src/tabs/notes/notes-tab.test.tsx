// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, IpcClient } from "../../backend/types";
import {
  POE1_XML,
  createDeferred,
  currentNotes,
  importBuild,
  openTab,
  renderApp,
  submitImport,
} from "../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { openBuilds, saveBuildWithNotes } from "../../header/modals/builds/test-helpers";

const NO_SELECTION = 0;

function area(): HTMLTextAreaElement {
  return screen.getByLabelText<HTMLTextAreaElement>("Build notes");
}

function type(text: string): void {
  fireEvent.change(area(), { target: { value: text } });
}

async function openNotes(): Promise<IpcClient> {
  const client = await renderApp();
  await importBuild(POE1_XML);
  openTab("Notes");
  return client;
}

async function expectNotes(client: IpcClient, notes: string): Promise<void> {
  await vi.waitFor(async () => {
    await expect(currentNotes(client)).resolves.toBe(notes);
  });
}

/** Makes the next change of the notes wait until the test resolves it. */
function holdNextSave(client: IpcClient): () => void {
  const gate = createDeferred<string>();
  const update = client.updateNotes.bind(client);
  vi.spyOn(client, "updateNotes").mockImplementationOnce(async (notes): Promise<BuildView> => {
    await gate.promise;
    return update(notes);
  });
  return () => {
    gate.resolve("go");
  };
}

describe("live notes", () => {
  it("become part of the build while the user types", async () => {
    const client = await openNotes();
    type("Plan");
    await expectNotes(client, "Plan");
    await screen.findByText("Unsaved changes");
    type("");
    await expectNotes(client, "");
    expect(area().value).toBe("");
  });

  it("send the changes during a slow save together and keep the newest text", async () => {
    const client = await openNotes();
    const release = holdNextSave(client);
    const update = vi.mocked(client.updateNotes);
    type("a");
    await vi.waitFor(() => {
      expect(update.mock.calls).toStrictEqual([["a"]]);
    });
    type("ab");
    type("abc");
    release();
    await expectNotes(client, "abc");
    expect(update.mock.calls).toStrictEqual([["a"], ["abc"]]);
    expect(area().value).toBe("abc");
  });

  it("keep text that the backend does not have yet across a tab switch", async () => {
    const client = await openNotes();
    const release = holdNextSave(client);
    type("Slow");
    openTab("Items");
    openTab("Notes");
    expect(area().value).toBe("Slow");
    release();
    await expectNotes(client, "Slow");
    expect(area().value).toBe("Slow");
  });

  it("ask before an import when the backend does not have the text yet", async () => {
    const client = await openNotes();
    const release = holdNextSave(client);
    type("Slow");
    await submitImport(POE1_XML);
    await expect(screen.findByRole("dialog", { name: "Save changes" })).resolves.toBeInstanceOf(
      HTMLElement,
    );
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    release();
    await expectNotes(client, "Slow");
  });

  it("do not go to the build that a load is bringing in", async () => {
    const client = await renderApp();
    const update = vi.spyOn(client, "updateNotes");
    await saveBuildWithNotes(client, "Alpha");
    const alphaNotes = await currentNotes(client);
    openTab("Notes");
    type("Dirty");
    await expectNotes(client, "Dirty");
    const gate = createDeferred<string>();
    const load = client.loadSavedBuild.bind(client);
    vi.spyOn(client, "loadSavedBuild").mockImplementationOnce(async (name) => {
      await gate.promise;
      return load(name);
    });
    const dialog = await openBuilds();
    fireEvent.click(await within(dialog).findByRole("button", { name: "Load Alpha" }));
    const question = await screen.findByRole("dialog", { name: "Save changes" });
    fireEvent.click(within(question).getByRole("button", { name: "Don't Save" }));
    await vi.waitFor(() => {
      expect(client.loadSavedBuild).toHaveBeenCalledExactlyOnceWith("Alpha");
    });

    type("Typed during the load");
    gate.resolve("go");
    await vi.waitFor(() => {
      expect(screen.queryByText("Unsaved changes")).toBeNull();
    });
    await expectNotes(client, alphaNotes);
    expect(update).not.toHaveBeenCalledWith("Typed during the load");
    expect(area().value).toBe(alphaNotes);

    type("After the load");
    await expectNotes(client, "After the load");
  });

  it("follow undo", async () => {
    const client = await openNotes();
    const original = area().value;
    type("New");
    await expectNotes(client, "New");
    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    await vi.waitFor(() => {
      expect(area().value).toBe(original);
    });
  });
});

describe("notes colors", () => {
  it("color the selected text with a button", async () => {
    const client = await openNotes();
    type("a fire b");
    area().setSelectionRange("a ".length, "a fire".length);
    fireEvent.click(screen.getByRole("button", { name: "FIRE" }));
    await expectNotes(client, "a ^xB97123fire^7 b");
    expect(area().value).toBe("a fire b");
    expect(area().selectionStart).toBe("a fire".length);

    area().setSelectionRange(NO_SELECTION, NO_SELECTION);
    fireEvent.click(screen.getByRole("button", { name: "DEFAULT" }));
    await expectNotes(client, "^7a ^xB97123fire^7 b");
  });

  it("have the focus when the tab opens, as upstream", async () => {
    await openNotes();
    expect(document.activeElement).toBe(area());
  });

  it("hide the color codes at first, as upstream, and show them on request", async () => {
    await openNotes();
    type("a ^xB97123fire");
    expect(area().value).toBe("a fire");
    expect(screen.queryByText("^xB97123")).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Show Color Codes" }));
    expect(area().value).toBe("a ^xB97123fire");
    expect(screen.getByText("^xB97123").className).toBe("notes-code");

    fireEvent.click(screen.getByRole("button", { name: "Hide Color Codes" }));
    expect(area().value).toBe("a fire");
  });

  it("keep the codes when the user edits the text without them", async () => {
    const client = await openNotes();
    type("a ^xB97123fire");
    type("a fire!");
    await expectNotes(client, "a ^xB97123fire!");
    expect(screen.getByText("fire!").style.color).toBe("rgb(185, 113, 35)");
  });

  it("undo and redo each change, also a color, with Ctrl+Z and Ctrl+Y", async () => {
    const client = await openNotes();
    const original = await currentNotes(client);
    type("a fire b");
    area().setSelectionRange("a ".length, "a fire".length);
    fireEvent.click(screen.getByRole("button", { name: "FIRE" }));
    await expectNotes(client, "a ^xB97123fire^7 b");

    fireEvent.keyDown(area(), { ctrlKey: true, key: "z" });
    await expectNotes(client, "a fire b");
    fireEvent.keyDown(area(), { ctrlKey: true, key: "y" });
    await expectNotes(client, "a ^xB97123fire^7 b");
    fireEvent.keyDown(area(), { key: "z", metaKey: true });
    fireEvent.keyDown(area(), { key: "z", metaKey: true });
    await expectNotes(client, original);
    expect(area().value).toBe(original);
  });
});
