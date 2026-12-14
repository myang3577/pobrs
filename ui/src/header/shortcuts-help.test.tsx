// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

// Test bodies read as one sequence of user steps.

import { describe, expect, it } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { ShortcutsHelp } from "./ShortcutsHelp";
import { createElement } from "react";

function dialog(): HTMLElement | null {
  return screen.queryByRole("dialog", { name: "Keyboard shortcuts" });
}

describe(ShortcutsHelp, () => {
  it("toggles the cheatsheet with its button and with Escape", () => {
    render(createElement(ShortcutsHelp));
    expect(dialog()).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Keyboard shortcuts" }));
    expect(dialog()?.textContent).toContain("Ctrl/Cmd+Shift+Z or Ctrl+Y");
    expect(dialog()?.textContent).toMatch(/Ctrl\/Cmd\+S.*Escape/u);
    expect(dialog()?.textContent).toContain("Mouse wheel");

    fireEvent.keyDown(document, { key: "Escape" });
    expect(dialog()).toBeNull();
  });

  it("toggles with the ? key outside text fields", () => {
    render(
      createElement("div", undefined, createElement(ShortcutsHelp), createElement("input", {})),
    );

    fireEvent.keyDown(document.body, { key: "?" });
    expect(dialog()).toBeInstanceOf(HTMLElement);
    fireEvent.keyDown(document.body, { key: "?" });
    expect(dialog()).toBeNull();
  });

  it("toggles with F1, also from a text field", () => {
    render(
      createElement(
        "div",
        undefined,
        createElement(ShortcutsHelp),
        createElement("input", { "aria-label": "Name" }),
      ),
    );

    fireEvent.keyDown(screen.getByLabelText("Name"), { key: "F1" });
    expect(dialog()?.textContent).toContain("Ctrl/Cmd+1 to 7");
    expect(dialog()?.textContent).toContain("Ctrl+W");
    fireEvent.keyDown(document.body, { key: "F1" });
    expect(dialog()).toBeNull();
  });

  it("leaves ? to text fields, modified keys, and other dialogs", () => {
    render(
      createElement(
        "div",
        undefined,
        createElement(ShortcutsHelp),
        createElement("input", { "aria-label": "Name" }),
        createElement("div", { "aria-label": "Other", role: "dialog" }),
      ),
    );

    fireEvent.keyDown(screen.getByLabelText("Name"), { key: "?" });
    expect(dialog()).toBeNull();
    fireEvent.keyDown(document.body, { ctrlKey: true, key: "?" });
    expect(dialog()).toBeNull();
    fireEvent.keyDown(document.body, { key: "?" });
    expect(dialog()).toBeNull();
  });
});
