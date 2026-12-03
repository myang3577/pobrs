// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.

import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import type { JSX } from "react";
import { useHistoryShortcuts } from "../../state/use-history-shortcuts";

const onUndo = vi.fn<() => void>();
const onRedo = vi.fn<() => void>();

interface HarnessProps {
  readonly canUndo?: boolean;
  readonly canRedo?: boolean;
  readonly dialog?: boolean;
}

function Harness({ canUndo = true, canRedo = true, dialog = false }: HarnessProps): JSX.Element {
  useHistoryShortcuts({ canRedo, canUndo, onRedo, onUndo });
  return (
    <div>
      <input aria-label="Name" />
      <textarea aria-label="Notes" />
      <select aria-label="Class">
        <option>Witch</option>
      </select>
      <div aria-label="Rich" contentEditable suppressContentEditableWarning role="textbox" />
      {dialog && (
        <div role="dialog" aria-label="Saved">
          <button type="button">Close</button>
        </div>
      )}
      <button type="button">Plain</button>
    </div>
  );
}

/** Dispatches a key down on the target. Returns whether the shortcut was left alone. */
function press(target: Element, init: KeyboardEventInit): boolean {
  const event = new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init });
  target.dispatchEvent(event);
  return !event.defaultPrevented;
}

beforeEach(() => {
  onUndo.mockClear();
  onRedo.mockClear();
});

describe("history shortcuts", () => {
  it("undo with Ctrl+Z and Cmd+Z, and prevent the default", () => {
    render(<Harness />);
    const plain = screen.getByRole("button", { name: "Plain" });
    expect(press(plain, { ctrlKey: true, key: "z" })).toBe(false);
    expect(press(document.body, { key: "z", metaKey: true })).toBe(false);
    expect(onUndo).toHaveBeenCalledTimes(2);
    expect(onRedo).not.toHaveBeenCalled();
  });

  it("redo with Cmd+Shift+Z, Ctrl+Shift+Z, and Ctrl+Y", () => {
    render(<Harness />);
    expect(press(document.body, { key: "Z", metaKey: true, shiftKey: true })).toBe(false);
    expect(press(document.body, { ctrlKey: true, key: "z", shiftKey: true })).toBe(false);
    expect(press(document.body, { ctrlKey: true, key: "y" })).toBe(false);
    expect(onRedo).toHaveBeenCalledTimes(3);
    expect(onUndo).not.toHaveBeenCalled();
  });

  it("do nothing without the modifier key", () => {
    render(<Harness />);
    expect(press(document.body, { key: "z" })).toBe(true);
    expect(press(document.body, { key: "y" })).toBe(true);
    expect(onUndo).not.toHaveBeenCalled();
    expect(onRedo).not.toHaveBeenCalled();
  });

  it("do nothing when undo or redo is not available", () => {
    render(<Harness canUndo={false} canRedo={false} />);
    press(document.body, { ctrlKey: true, key: "z" });
    press(document.body, { ctrlKey: true, key: "y" });
    expect(onUndo).not.toHaveBeenCalled();
    expect(onRedo).not.toHaveBeenCalled();
  });

  it("stay with native editing in an input, text area, select box, and editable element", () => {
    render(<Harness />);
    const fields = [
      screen.getByLabelText("Name"),
      screen.getByLabelText("Notes"),
      screen.getByLabelText("Class"),
      screen.getByLabelText("Rich"),
    ];
    for (const field of fields) {
      expect(press(field, { ctrlKey: true, key: "z" })).toBe(true);
      expect(press(field, { key: "Z", metaKey: true, shiftKey: true })).toBe(true);
      expect(press(field, { ctrlKey: true, key: "y" })).toBe(true);
    }
    expect(onUndo).not.toHaveBeenCalled();
    expect(onRedo).not.toHaveBeenCalled();
  });

  it("stay with an open dialog", () => {
    render(<Harness dialog />);
    expect(press(screen.getByRole("button", { name: "Close" }), { ctrlKey: true, key: "z" })).toBe(
      true,
    );
    expect(press(document.body, { ctrlKey: true, key: "y" })).toBe(true);
    expect(onUndo).not.toHaveBeenCalled();
    expect(onRedo).not.toHaveBeenCalled();
  });
});
