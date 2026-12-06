// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { CopyButton } from "./CopyButton";
import { DiscardChangesModal } from "./modals/DiscardChangesModal";
import type { JSX } from "react";
import { Modal } from "./modals/Modal";
import { NewBuildButton } from "./NewBuildButton";
import { SavedBuildDeleteButtons } from "./modals/SavedBuildDeleteButtons";

afterEach(() => {
  vi.restoreAllMocks();
  Reflect.deleteProperty(navigator, "clipboard");
  Reflect.deleteProperty(document, "execCommand");
});

describe("newBuildButton and discardChangesModal", () => {
  it("invokes onNewBuild directly when clicked", () => {
    const onNewBuild = vi.fn<() => void>();
    render(<NewBuildButton onNewBuild={onNewBuild} />);
    fireEvent.click(screen.getByRole("button", { name: "New Build" }));
    expect(onNewBuild).toHaveBeenCalledExactlyOnceWith();
  });

  it("names the active build or Untitled and invokes confirm or cancel", () => {
    const onConfirm = vi.fn<() => void>();
    const onCancel = vi.fn<() => void>();
    const { rerender } = render(
      <DiscardChangesModal activeBuildName={null} onConfirm={onConfirm} onCancel={onCancel} />,
    );
    expect(screen.getByText(/Untitled/u)).toBeInstanceOf(HTMLElement);
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onCancel).toHaveBeenCalledExactlyOnceWith();

    rerender(
      <DiscardChangesModal activeBuildName="My Jugg" onConfirm={onConfirm} onCancel={onCancel} />,
    );
    expect(screen.getByText(/My Jugg/u)).toBeInstanceOf(HTMLElement);
    fireEvent.click(screen.getByRole("button", { name: "Discard changes" }));
    expect(onConfirm).toHaveBeenCalledExactlyOnceWith();

    fireEvent.keyDown(document, { key: "Escape" });
    expect(onCancel).toHaveBeenCalledTimes(2);
  });
});

describe("copyButton rejection fallback and focus", () => {
  it("falls back to execCommand when clipboard.writeText rejects and preserves focus", async () => {
    const writeText = vi
      .fn<(text: string) => Promise<void>>()
      .mockRejectedValue(new Error("NotAllowedError"));
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    const execCommand = vi.fn<(command: string) => boolean>().mockReturnValue(true);
    Object.defineProperty(document, "execCommand", { configurable: true, value: execCommand });

    render(<CopyButton label="share code" text="SHARE_CODE" />);
    const button = screen.getByRole("button", { name: "Copy share code" });
    button.focus();
    fireEvent.click(button);

    await expect(screen.findByText("Copied!")).resolves.toBeInstanceOf(HTMLElement);
    expect(execCommand).toHaveBeenCalledWith("copy");
    expect(document.activeElement).toBe(button);
  });
});

describe("modal focusable selector", () => {
  it("excludes hidden inputs and tabindex=-1 links from the focus trap", () => {
    render(
      <Modal title="Trap test" onClose={vi.fn<() => void>()}>
        <input type="hidden" value="secret" />
        <a href="#skip" tabIndex={-1}>
          Skipped link
        </a>
        <a href="#keep">Kept link</a>
      </Modal>,
    );
    const closeBtn = screen.getByRole("button", { name: "Close" });
    const keptLink = screen.getByRole("link", { name: "Kept link" });
    expect(document.activeElement).toBe(closeBtn);

    fireEvent.keyDown(document, { key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(keptLink);

    fireEvent.keyDown(document, { key: "Tab" });
    expect(document.activeElement).toBe(closeBtn);
  });
});

describe(SavedBuildDeleteButtons, () => {
  it("asks for confirmation before a saved build is deleted", () => {
    const onRequest = vi.fn<() => void>();
    const onConfirm = vi.fn<() => void>();
    const onCancel = vi.fn<() => void>();
    function buttons(confirming: boolean): JSX.Element {
      return (
        <SavedBuildDeleteButtons
          busy={false}
          confirming={confirming}
          name="Alpha"
          onCancel={onCancel}
          onConfirm={onConfirm}
          onRequest={onRequest}
        />
      );
    }
    const { rerender } = render(buttons(false));
    fireEvent.click(screen.getByRole("button", { name: "Delete Alpha" }));
    expect(onRequest).toHaveBeenCalledExactlyOnceWith(expect.anything());
    expect(screen.queryByRole("button", { name: "Confirm delete Alpha" })).toBeNull();

    rerender(buttons(true));
    fireEvent.click(screen.getByRole("button", { name: "Cancel delete Alpha" }));
    fireEvent.click(screen.getByRole("button", { name: "Confirm delete Alpha" }));
    expect([onCancel.mock.calls.length, onConfirm.mock.calls.length]).toStrictEqual([1, 1]);
    expect(screen.queryByRole("button", { name: "Delete Alpha" })).toBeNull();
  });
});
