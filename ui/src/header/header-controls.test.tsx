// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// WKWebView blur events deliver `relatedTarget: null`.
/* oxlint-disable unicorn/no-null */

import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { CopyButton } from "./CopyButton";
import { Modal } from "./Modal";
import { NewBuildButton } from "./NewBuildButton";

afterEach(() => {
  vi.restoreAllMocks();
  Reflect.deleteProperty(navigator, "clipboard");
  Reflect.deleteProperty(document, "execCommand");
});

function renderNewBuild(): {
  readonly onNewBuild: ReturnType<typeof vi.fn<() => void>>;
  readonly outside: HTMLElement;
} {
  const onNewBuild = vi.fn<() => void>();
  render(
    <div>
      <NewBuildButton needsConfirm onNewBuild={onNewBuild} />
      <button type="button">Outside</button>
    </div>,
  );
  return { onNewBuild, outside: screen.getByRole("button", { name: "Outside" }) };
}

describe("newBuildButton focus and dismissal", () => {
  it("focuses Confirm new?, survives null-relatedTarget blur, and confirms", () => {
    const { onNewBuild } = renderNewBuild();
    const trigger = screen.getByRole("button", { name: "New Build" });
    trigger.focus();
    fireEvent.click(trigger);

    const confirm = screen.getByRole("button", { name: "Confirm new?" });
    const cancel = screen.getByRole("button", { name: "Cancel" });
    expect(document.activeElement).toBe(confirm);

    // Simulate WKWebView/Safari: Cancel is focused, user clicks Confirm new? with null blur.
    cancel.focus();
    fireEvent.pointerDown(confirm);
    fireEvent.blur(cancel, { relatedTarget: null });
    expect(screen.getByRole("button", { name: "Confirm new?" })).toBeInstanceOf(HTMLElement);

    fireEvent.click(confirm);
    expect(onNewBuild.mock.calls).toStrictEqual([[]]);
  });

  it("restores focus on Cancel and Escape, and dismisses on outside pointerdown/focusin", () => {
    const { onNewBuild, outside } = renderNewBuild();
    fireEvent.click(screen.getByRole("button", { name: "New Build" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "New Build" }));

    fireEvent.click(screen.getByRole("button", { name: "New Build" }));
    fireEvent.keyDown(document, { key: "Escape" });
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "New Build" }));

    fireEvent.click(screen.getByRole("button", { name: "New Build" }));
    fireEvent.pointerDown(outside);
    expect(screen.queryByRole("button", { name: "Confirm new?" })).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "New Build" }));
    outside.focus();
    fireEvent.focusIn(outside);
    expect(screen.queryByRole("button", { name: "Confirm new?" })).toBeNull();
    expect(onNewBuild).not.toHaveBeenCalled();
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
