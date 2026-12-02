// Test bodies read as one sequence of user steps.

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { POE1_XML, currentBuild, importBuild, openTab, renderApp } from "./test-support";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";

afterEach(() => {
  Reflect.deleteProperty(navigator, "clipboard");
});

function stubClipboard(): ReturnType<typeof vi.fn<(text: string) => Promise<void>>> {
  const writeText = vi.fn<(text: string) => Promise<void>>().mockResolvedValue();
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
  return writeText;
}

/** Imports a build and opens the export modal. */
async function openExportModal(): Promise<HTMLElement> {
  await renderApp();
  await importBuild(POE1_XML);
  fireEvent.click(screen.getByRole("button", { name: "Export" }));
  return screen.findByRole("dialog", { name: "Export build" });
}

describe("header new build", () => {
  it("starts a clean build of the active game", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    fireEvent.click(screen.getByRole("button", { name: "New Build" }));
    await screen.findByText("Started a new PoE 1 build.");

    const build = await currentBuild(client);
    expect(build.level).toBe(1);
    expect(build.class_name).toBe("Marauder");
    // Only the class start node.
    expect(build.allocated_nodes).toStrictEqual([1]);
    expect(build.skills).toStrictEqual([]);
    expect(build.items).toStrictEqual([]);
  });

  it("starts a PoE 2 build after switching the game, without an imported build", async () => {
    const client = await renderApp();
    fireEvent.click(screen.getByRole("button", { name: "PoE 2" }));
    await screen.findByRole("button", { name: "PoE 2", pressed: true });
    fireEvent.click(screen.getByRole("button", { name: "New Build" }));
    await screen.findByText("Started a new PoE 2 build.");

    const build = await currentBuild(client);
    expect(build.game).toBe("poe2");
    expect(build.class_name).toBe("Warrior");
    await expect(screen.findByText("Warrior · Lv 1")).resolves.toBeInstanceOf(HTMLElement);
  });
});

describe("header export modal", () => {
  it("disables Export without a build", async () => {
    await renderApp();
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Export" }).disabled).toBe(true);
  });

  it("shows the share code and the XML", async () => {
    const dialog = within(await openExportModal());
    expect(dialog.getByLabelText<HTMLTextAreaElement>("Share code").value).not.toBe("");
    expect(dialog.getByLabelText<HTMLTextAreaElement>("Build XML").value).toContain(
      "<PathOfBuilding>",
    );
  });

  it("copies the share code and the XML", async () => {
    const writeText = stubClipboard();
    const dialog = within(await openExportModal());

    fireEvent.click(dialog.getByRole("button", { name: "Copy share code" }));
    await expect(dialog.findByText("Copied!")).resolves.toBeInstanceOf(HTMLElement);
    fireEvent.click(dialog.getByRole("button", { name: "Copy build XML" }));
    await vi.waitFor(() => {
      expect(writeText).toHaveBeenCalledTimes(2);
    });
    expect(writeText.mock.calls[0]?.[0]).toBe(
      dialog.getByLabelText<HTMLTextAreaElement>("Share code").value,
    );
    expect(writeText.mock.calls[1]?.[0]).toContain("<PathOfBuilding>");
  });

  it("shows a failed copy and closes with Close and Escape", async () => {
    stubClipboard().mockRejectedValue(new Error("denied"));
    const dialog = within(await openExportModal());

    fireEvent.click(dialog.getByRole("button", { name: "Copy share code" }));
    await expect(dialog.findByText("Copy failed")).resolves.toBeInstanceOf(HTMLElement);
    fireEvent.click(dialog.getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog")).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Export" }));
    await screen.findByRole("dialog", { name: "Export build" });
    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

describe("header export modal and edits", () => {
  it("stays open when the build changes, and does not open again from the Import tab", async () => {
    const dialog = within(await openExportModal());
    openTab("Skills");
    fireEvent.click(screen.getByLabelText("Enable skill group Main"));
    await vi.waitFor(() => {
      expect(screen.getByLabelText<HTMLInputElement>("Enable skill group Main").checked).toBe(
        false,
      );
    });
    expect(screen.getByRole("dialog", { name: "Export build" })).toBeInstanceOf(HTMLElement);

    fireEvent.click(dialog.getByRole("button", { name: "Close" }));
    openTab("Import");
    fireEvent.click(screen.getByRole("button", { name: "Generate Share Code" }));
    await screen.findByText("Exported the active build.");
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
