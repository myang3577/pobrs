// @vitest-environment jsdom

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { POE1_XML, createDeferred, importBuild, openTab, renderApp } from "../testing/test-support";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, renderHook, screen, within } from "@testing-library/react";
import type { IpcClient } from "../backend/types";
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

  it("blocks but ignores a held key and a press while the previous save runs", async () => {
    const gate = createDeferred<boolean>();
    const slowSave = vi.fn<() => Promise<void>>(async () => {
      await gate.promise;
    });
    renderHook(() => {
      useSaveShortcut(slowSave);
    });
    expect(pressPrevented(document.body, { ctrlKey: true, key: "s", repeat: true })).toBe(true);
    expect(slowSave).not.toHaveBeenCalled();

    expect(pressPrevented(document.body, { ctrlKey: true, key: "s" })).toBe(true);
    expect(pressPrevented(document.body, { ctrlKey: true, key: "s" })).toBe(true);
    expect(slowSave.mock.calls).toStrictEqual([[]]);

    gate.resolve(true);
    await vi.waitFor(() => {
      pressPrevented(document.body, { key: "s", metaKey: true });
      expect(slowSave).toHaveBeenCalledTimes(2);
    });
  });

  it("calls the latest save action without a new listener", () => {
    const add = vi.spyOn(document, "addEventListener");
    const next = vi.fn<() => void>();
    const { rerender } = renderHook(
      ({ action }: { readonly action: () => void }) => {
        useSaveShortcut(action);
      },
      { initialProps: { action: onSave } },
    );
    rerender({ action: next });
    pressPrevented(document.body, { ctrlKey: true, key: "s" });
    expect(onSave).not.toHaveBeenCalled();
    expect(next.mock.calls).toStrictEqual([[]]);
    expect(add.mock.calls.filter(([type]) => type === "keydown")).toHaveLength(1);
    add.mockRestore();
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

/** Renders the app with a build saved as `Named`, with the Notes tab open. */
async function renderNamedBuild(): Promise<IpcClient> {
  const client = await renderApp();
  await importBuild(POE1_XML);
  await client.saveBuild("Named");
  // A UI edit refreshes the view with the saved build name.
  openTab("Notes");
  fireEvent.change(screen.getByLabelText("Build notes"), { target: { value: "Draft" } });
  fireEvent.click(screen.getByRole("button", { name: "Save notes" }));
  await screen.findByText("Named");
  return client;
}

describe("save shortcut in the app", () => {
  it("saves a named build with Ctrl+S from the notes text area", async () => {
    const client = await renderNamedBuild();
    const save = vi.spyOn(client, "saveBuild");

    expect(pressPrevented(screen.getByLabelText("Build notes"), { ctrlKey: true, key: "s" })).toBe(
      true,
    );

    await vi.waitFor(() => {
      expect(save).toHaveBeenCalledWith("Named");
    });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("confirms a quick save of a clean build in the header on any tab", async () => {
    const client = await renderNamedBuild();
    // Saving again makes the build clean.
    await client.saveBuild("Named");
    const save = vi.spyOn(client, "saveBuild");
    openTab("Tree");

    fireEvent.keyDown(document.body, { ctrlKey: true, key: "s" });
    fireEvent.keyDown(document.body, { ctrlKey: true, key: "s" });

    const header = within(screen.getByRole("banner"));
    const notice = await header.findByText('Saved "Named"');
    expect(notice.getAttribute("role")).toBe("status");
    expect(save.mock.calls).toStrictEqual([["Named"]]);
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
