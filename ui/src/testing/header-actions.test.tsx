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

/** Starts a new build via the Saved builds dialog shortcut (`Ctrl+N`). */
async function triggerNewBuild(): Promise<void> {
  fireEvent.click(screen.getByRole("button", { name: "Builds" }));
  await screen.findByRole("dialog", { name: "Saved builds" });
  fireEvent.keyDown(document, { ctrlKey: true, key: "n" });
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
    await screen.findByText("Unsaved changes");
    const newBuildSpy = vi.spyOn(client, "newBuild");

    await triggerNewBuild();
    const dialog = await screen.findByRole("dialog", { name: "Save changes" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect([newBuildSpy.mock.calls.length, screen.queryByRole("dialog")]).toStrictEqual([0, null]);

    await triggerNewBuild();
    const confirmDialog = await screen.findByRole("dialog", { name: "Save changes" });
    fireEvent.click(within(confirmDialog).getByRole("button", { name: "Don't Save" }));
    openTab("Import/Export Build");
    await screen.findByText("Started a new PoE 1 build.");
    const build = await currentBuild(client);
    expect([build.level, build.is_dirty]).toStrictEqual([1, false]);
  });

  it("starts a clean build immediately when there are no unsaved changes", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    await triggerNewBuild();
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
    await triggerNewBuild();
    await screen.findByText("Started a new PoE 2 build.");

    const build = await currentBuild(client);
    expect(build.game).toBe("poe2");
    expect(build.class_name).toBe("Warrior");
    await findHeader({ className: "Warrior", level: 1 });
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
