// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { POE1_XML, importBuild, openTab, renderApp } from "../testing/test-support";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, renderHook, screen, within } from "@testing-library/react";
import { useSaveShortcut } from "./use-save-shortcut";

const onSave = vi.fn<() => void>();

/** Dispatches a key down on the target. Returns whether the default action was prevented. */
function pressPrevented(target: Element, init: KeyboardEventInit): boolean {
  const event = new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init });
  target.dispatchEvent(event);
  return event.defaultPrevented;
}

beforeEach(() => {
  onSave.mockClear();
});

describe(useSaveShortcut, () => {
  it("saves with Ctrl+S and Cmd+S, also from a text area", () => {
    renderHook(() => {
      useSaveShortcut(onSave);
    });
    const field = document.createElement("textarea");
    document.body.append(field);
    expect(pressPrevented(field, { ctrlKey: true, key: "s" })).toBe(true);
    expect(pressPrevented(document.body, { key: "S", metaKey: true })).toBe(true);
    expect(onSave).toHaveBeenCalledTimes(2);
    field.remove();
  });

  it("blocks the webview save dialog without a build to save", () => {
    renderHook(() => {
      useSaveShortcut();
    });
    expect(pressPrevented(document.body, { ctrlKey: true, key: "s" })).toBe(true);
    expect(onSave).not.toHaveBeenCalled();
  });

  it("ignores Ctrl+Shift+S, Ctrl+Alt+S, a bare S, and an open dialog", () => {
    renderHook(() => {
      useSaveShortcut(onSave);
    });
    expect(pressPrevented(document.body, { ctrlKey: true, key: "s", shiftKey: true })).toBe(false);
    expect(pressPrevented(document.body, { altKey: true, ctrlKey: true, key: "s" })).toBe(false);
    expect(pressPrevented(document.body, { key: "s" })).toBe(false);
    const dialog = document.createElement("div");
    document.body.append(dialog);
    dialog.setAttribute("role", "dialog");
    expect(pressPrevented(document.body, { ctrlKey: true, key: "s" })).toBe(true);
    expect(onSave).not.toHaveBeenCalled();
    dialog.remove();
  });
});

describe("save shortcut in the app", () => {
  it("saves a named build with Ctrl+S from the notes text area", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    await client.saveBuild("Named");
    const save = vi.spyOn(client, "saveBuild");
    // A UI edit refreshes the view with the saved build name.
    openTab("Notes");
    fireEvent.change(screen.getByLabelText("Build notes"), { target: { value: "Draft" } });
    fireEvent.click(screen.getByRole("button", { name: "Save notes" }));
    await screen.findByText("Named");

    expect(pressPrevented(screen.getByLabelText("Build notes"), { ctrlKey: true, key: "s" })).toBe(
      true,
    );

    await vi.waitFor(() => {
      expect(save).toHaveBeenCalledWith("Named");
    });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("opens Saved builds with Cmd+S to name an untitled build", async () => {
    const client = await renderApp();
    const save = vi.spyOn(client, "saveBuild");
    fireEvent.keyDown(document.body, { key: "s", metaKey: true });
    expect(screen.queryByRole("dialog")).toBeNull();
    await importBuild(POE1_XML);

    fireEvent.keyDown(document.body, { key: "s", metaKey: true });

    const dialog = await screen.findByRole("dialog", { name: "Saved builds" });
    expect(within(dialog).getByLabelText<HTMLInputElement>("Build name").value).toBe("");
    expect(save).not.toHaveBeenCalled();
  });
});
