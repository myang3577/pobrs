// @vitest-environment jsdom

// Call counts of zero read clearer as literals.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

import { POE1_XML, importBuild, openTab, renderApp } from "../../testing/test-support";
import { act, fireEvent, renderHook, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { useUnsavedGuard } from "./use-unsaved-guard";

/** Renders the guard and requests one action. */
function requestOnce(dirty: boolean): {
  readonly action: ReturnType<typeof vi.fn<() => void>>;
  readonly guard: { readonly current: ReturnType<typeof useUnsavedGuard> };
} {
  const { result } = renderHook(() => useUnsavedGuard(dirty));
  const action = vi.fn<() => void>();
  act(() => {
    result.current.request(action);
  });
  return { action, guard: result };
}

describe("unsaved changes guard", () => {
  it("runs a requested action at once when the build is clean", () => {
    const { action, guard } = requestOnce(false);

    expect(action.mock.calls).toStrictEqual([[]]);
    expect(guard.current.pending).toBeUndefined();
  });

  it("holds the action of a dirty build until confirm, and runs it once", () => {
    const { action, guard } = requestOnce(true);
    const heldCalls = action.mock.calls.length;
    const held = guard.current.pending;
    act(() => {
      guard.current.confirm();
    });
    act(() => {
      guard.current.confirm();
    });

    expect([heldCalls, typeof held]).toStrictEqual([0, "function"]);
    expect(action.mock.calls).toStrictEqual([[]]);
    expect(guard.current.pending).toBeUndefined();
  });

  it("drops the held action on cancel", () => {
    const { action, guard } = requestOnce(true);
    act(() => {
      guard.current.cancel();
    });

    expect(action).not.toHaveBeenCalled();
    expect(guard.current.pending).toBeUndefined();
  });

  it("follows the latest dirty state", () => {
    const { result, rerender } = renderHook(
      ({ dirty }: { readonly dirty: boolean }) => useUnsavedGuard(dirty),
      { initialProps: { dirty: true } },
    );
    rerender({ dirty: false });
    const action = vi.fn<() => void>();
    act(() => {
      result.current.request(action);
    });

    expect(action.mock.calls).toStrictEqual([[]]);
  });
});

function switchGame(game: "PoE 1" | "PoE 2"): void {
  const switcher = within(screen.getByRole("group", { name: "Game switcher" }));
  fireEvent.click(switcher.getByRole("button", { name: game }));
}

async function findActiveGame(game: "PoE 1" | "PoE 2"): Promise<HTMLElement> {
  return screen.findByRole("button", { name: game, pressed: true });
}

async function answerDialog(answer: "Cancel" | "Don't Save"): Promise<void> {
  const dialog = await screen.findByRole("dialog", { name: "Save changes" });
  fireEvent.click(within(dialog).getByRole("button", { name: answer }));
}

function typeInto(label: string, value: string): void {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}

function textOf(label: string): string {
  return screen.getByLabelText<HTMLTextAreaElement>(label).value;
}

describe("game switch guard", () => {
  it("asks before it replaces an imported build without a saved name", async () => {
    await renderApp();
    await importBuild(POE1_XML);
    switchGame("PoE 2");
    await answerDialog("Cancel");
    expect(screen.getByLabelText<HTMLInputElement>("Character level").value).toBe("90");

    fireEvent.click(screen.getByRole("button", { name: "Builds" }));
    const builds = await screen.findByRole("dialog", { name: "Saved builds" });
    typeInto("Build name", "Imported");
    fireEvent.click(within(builds).getByRole("button", { name: "Save" }));
    await within(builds).findByRole("option", { name: "Imported", selected: true });
    fireEvent.click(within(builds).getByRole("button", { name: "Close" }));
    switchGame("PoE 2");
    await expect(findActiveGame("PoE 2")).resolves.toBeInstanceOf(HTMLElement);
  });

  it("keeps the notes of another tab when the user cancels", async () => {
    await renderApp();
    openTab("Notes");
    typeInto("Build notes", "Draft");
    openTab("Configuration");
    switchGame("PoE 2");
    await answerDialog("Cancel");
    openTab("Notes");
    expect(textOf("Build notes")).toBe("Draft");
  });

  it("drops unsaved custom modifiers only when the user confirms", async () => {
    await renderApp();
    openTab("Configuration");
    typeInto("Default modifiers", "+5 to Strength");
    await screen.findByText("Unsaved changes");
    switchGame("PoE 2");
    await answerDialog("Don't Save");
    await findActiveGame("PoE 2");
    switchGame("PoE 1");
    await findActiveGame("PoE 1");
    expect(textOf("Default modifiers")).toBe("");
  });

  it("does not ask after custom modifiers are edited back to the saved text", async () => {
    await renderApp();
    openTab("Configuration");
    typeInto("Default modifiers", "+5 to Strength");
    await screen.findByText("Unsaved changes");
    typeInto("Default modifiers", "");
    await vi.waitFor(() => {
      expect(screen.queryByText("Unsaved changes")).toBeNull();
    });
    switchGame("PoE 2");
    await expect(findActiveGame("PoE 2")).resolves.toBeInstanceOf(HTMLElement);
  });
});
