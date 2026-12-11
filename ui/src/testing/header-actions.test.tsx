// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */

import {
  POE1_XML,
  createDeferred,
  currentBuild,
  findHeader,
  importBuild,
  openTab,
  renderApp,
  renderLoadedPoe1,
} from "./test-support";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { BuildView } from "../backend/types";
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
  it("guards New Build with the discard modal when the build is dirty", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    openTab("Notes");
    fireEvent.change(screen.getByLabelText("Build notes"), { target: { value: "Unsaved edit" } });
    fireEvent.click(screen.getByRole("button", { name: "Save notes" }));
    await screen.findByText("Unsaved changes");
    const newBuildSpy = vi.spyOn(client, "newBuild");

    fireEvent.click(screen.getByRole("button", { name: "New Build" }));
    const dialog = await screen.findByRole("dialog", { name: "Discard unsaved changes?" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect([newBuildSpy.mock.calls.length, screen.queryByRole("dialog")]).toStrictEqual([0, null]);

    fireEvent.click(screen.getByRole("button", { name: "New Build" }));
    const confirmDialog = await screen.findByRole("dialog", { name: "Discard unsaved changes?" });
    fireEvent.click(within(confirmDialog).getByRole("button", { name: "Discard changes" }));
    openTab("Import/Export");
    await screen.findByText("Started a new PoE 1 build.");
    const build = await currentBuild(client);
    expect([build.level, build.is_dirty]).toStrictEqual([1, false]);
  });

  it("starts a clean build immediately when there are no unsaved changes", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    fireEvent.click(screen.getByRole("button", { name: "New Build" }));
    await screen.findByText("Started a new PoE 1 build.");
    const build = await currentBuild(client);
    expect([
      screen.queryByRole("dialog"),
      build.level,
      build.class_name,
      build.allocated_nodes,
      build.skills,
      build.items,
    ]).toStrictEqual([null, 1, "Marauder", [1], [], []]);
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
    await findHeader({ className: "Warrior", level: 1 });
  });
});

describe("header export modal", () => {
  it("enables Export for the startup build", async () => {
    await renderApp();
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Export" }).disabled).toBe(false);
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
    const buildXmlSummary = within(dialog).getByText("Build XML");
    expect(dialog.contains(document.activeElement)).toBe(true);

    // With collapsed <details>, Shift+Tab wraps to <summary> and skips the hidden textarea.
    closeBtn.focus();
    fireEvent.keyDown(document, { key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(buildXmlSummary);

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
    openTab("Import/Export");
    fireEvent.click(screen.getByRole("button", { name: "Generate Share Code" }));
    await screen.findByText("Exported the active build.");
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

describe("build header edits", () => {
  it("rounds the level, reverts invalid or failed drafts, and sends Enter plus blur once", async () => {
    const client = await renderLoadedPoe1();
    const setHeaderSpy = vi.spyOn(client, "setBuildHeader");

    const level = screen.getByLabelText<HTMLInputElement>("Character level");
    fireEvent.change(level, { target: { value: "50.5" } });
    fireEvent.blur(level);
    await screen.findByText("Unsaved changes");
    await findHeader({ ascendancy: "Juggernaut", className: "Marauder", level: 51 });
    expect(setHeaderSpy.mock.calls[0]?.[0].level).toBe(51);

    // Invalid empty input reverts draft to current saved level without calling backend.
    const updatedLevel = screen.getByLabelText<HTMLInputElement>("Character level");
    fireEvent.change(updatedLevel, { target: { value: "" } });
    fireEvent.blur(updatedLevel);
    expect(updatedLevel.value).toBe("51");
    expect(setHeaderSpy.mock.calls).toStrictEqual([[expect.objectContaining({ level: 51 })]]);

    // Failed commit reverts draft and Enter + blur fires only once while pending.
    const pending = createDeferred<BuildView>();
    setHeaderSpy.mockImplementationOnce(async () => pending.promise);
    fireEvent.change(updatedLevel, { target: { value: "60" } });
    fireEvent.keyDown(updatedLevel, { key: "Enter" });
    fireEvent.blur(updatedLevel);
    await vi.waitFor(() => {
      expect(setHeaderSpy).toHaveBeenCalledTimes(2);
    });
    pending.resolve(await currentBuild(client));

    setHeaderSpy.mockRejectedValueOnce(new Error("rejected header"));
    fireEvent.change(updatedLevel, { target: { value: "70" } });
    fireEvent.blur(updatedLevel);
    await screen.findByRole("alert");
    expect(updatedLevel.value).toBe("51");
  });

  it("sends no bandit when the build has a non-standard one", async () => {
    const client = await renderLoadedPoe1();
    const current = await currentBuild(client);
    const getBuildSpy = vi.spyOn(client, "getBuildView");
    getBuildSpy.mockResolvedValue({ ...current, bandit: "Kill All" });
    const setHeaderSpy = vi.spyOn(client, "setBuildHeader");

    // Re-import triggers refresh with non-standard bandit.
    await importBuild(POE1_XML);
    const level = screen.getByLabelText<HTMLInputElement>("Character level");
    fireEvent.change(level, { target: { value: "88" } });
    fireEvent.blur(level);
    await vi.waitFor(() => {
      expect(setHeaderSpy).toHaveBeenCalledWith(
        expect.objectContaining({ bandit: null, level: 88 }),
      );
    });
  });
});
