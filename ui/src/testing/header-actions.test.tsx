// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { POE1_XML, currentBuild, importBuild, openTab, renderApp } from "./test-support";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { CopyButton } from "../header/CopyButton";
import { createElement } from "react";

afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
  Reflect.deleteProperty(navigator, "clipboard");
  Reflect.deleteProperty(document, "execCommand");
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

async function flushTimers(ms: number): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

describe("header new build", () => {
  it("supports cancelling New Build when a build is active", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    const newBuildSpy = vi.spyOn(client, "newBuild");

    fireEvent.click(screen.getByRole("button", { name: "New Build" }));
    expect(newBuildSpy).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(newBuildSpy).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "New Build" })).toBeInstanceOf(HTMLElement);
  });

  it("starts a clean build after confirming New Build", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    fireEvent.click(screen.getByRole("button", { name: "New Build" }));
    fireEvent.click(screen.getByRole("button", { name: "Confirm new?" }));
    await screen.findByText("Started a new PoE 1 build.");

    const build = await currentBuild(client);
    expect(build.level).toBe(1);
    expect(build.class_name).toBe("Marauder");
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

  it("traps Tab focus inside the modal and restores focus on close", async () => {
    await renderApp();
    await importBuild(POE1_XML);
    const trigger = screen.getByRole<HTMLButtonElement>("button", { name: "Export" });
    trigger.focus();
    fireEvent.click(trigger);

    const dialog = await screen.findByRole("dialog", { name: "Export build" });
    const closeBtn = within(dialog).getByRole("button", { name: "Close" });
    const buildXmlArea = within(dialog).getByLabelText("Build XML");
    expect(dialog.contains(document.activeElement)).toBe(true);

    closeBtn.focus();
    fireEvent.keyDown(document, { key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(buildXmlArea);

    fireEvent.keyDown(document, { key: "Tab" });
    expect(document.activeElement).toBe(closeBtn);

    fireEvent.keyDown(document, { key: "Escape" });
    expect(document.activeElement).toBe(trigger);
  });
});

describe("copyButton fallback and reset timer", () => {
  it("falls back to execCommand when navigator.clipboard is unavailable", async () => {
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: undefined });
    const execCommand = vi.fn<(command: string) => boolean>().mockReturnValue(true);
    Object.defineProperty(document, "execCommand", { configurable: true, value: execCommand });

    render(createElement(CopyButton, { label: "share code", text: "SHARE_CODE" }));
    fireEvent.click(screen.getByRole("button", { name: "Copy share code" }));

    await expect(screen.findByText("Copied!")).resolves.toBeInstanceOf(HTMLElement);
    expect(execCommand).toHaveBeenCalledWith("copy");
  });

  it("does not schedule a timer while idle", () => {
    vi.useFakeTimers();
    stubClipboard();

    render(createElement(CopyButton, { label: "share code", text: "SHARE_CODE" }));
    expect(vi.getTimerCount()).toBe(0);
  });

  it("resets the 2s timer on repeated clicks while copied", async () => {
    vi.useFakeTimers();
    stubClipboard();

    render(createElement(CopyButton, { label: "share code", text: "SHARE_CODE" }));
    const button = screen.getByRole("button", { name: "Copy share code" });
    await act(async () => {
      fireEvent.click(button);
      await Promise.resolve();
    });
    expect(button.textContent).toBe("Copied!");
    expect(vi.getTimerCount()).toBe(1);

    await flushTimers(1500);
    await act(async () => {
      fireEvent.click(button);
      await Promise.resolve();
    });
    expect(vi.getTimerCount()).toBe(1);

    await flushTimers(1000);
    expect(button.textContent).toBe("Copied!");

    await flushTimers(1000);
    expect(button.textContent).toBe("Copy");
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
