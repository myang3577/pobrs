// Test bodies read as one sequence of user focus steps.
/* oxlint-disable eslint/max-statements */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { Modal } from "./Modal";

describe(Modal, () => {
  it("skips focusables inside a collapsed details element while keeping summary focusable", () => {
    render(
      <Modal title="Collapsed Details Modal" onClose={vi.fn<() => void>()}>
        <button type="button">Copy share code</button>
        <details>
          <summary>Build XML</summary>
          <textarea aria-label="Hidden XML" defaultValue="<PathOfBuilding/>" />
        </details>
      </Modal>,
    );

    const dialog = screen.getByRole("dialog", { name: "Collapsed Details Modal" });
    const closeBtn = within(dialog).getByRole("button", { name: "Close" });
    const summary = within(dialog).getByText("Build XML");
    const textarea = within(dialog).getByLabelText("Hidden XML");

    // Shift+Tab from first control wraps to <summary>, never to the collapsed <textarea>.
    closeBtn.focus();
    fireEvent.keyDown(document, { key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(summary);
    expect(document.activeElement).not.toBe(textarea);

    // Tab from <summary> (last visible focusable) wraps back to Close.
    fireEvent.keyDown(document, { key: "Tab" });
    expect(document.activeElement).toBe(closeBtn);

    // Expanding <details> exposes the <textarea> to the focus trap.
    summary.closest("details")?.setAttribute("open", "");
    closeBtn.focus();
    fireEvent.keyDown(document, { key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(textarea);

    fireEvent.keyDown(document, { key: "Tab" });
    expect(document.activeElement).toBe(closeBtn);
  });
});
