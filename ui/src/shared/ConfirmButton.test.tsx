import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { ConfirmButton } from "./ConfirmButton";
import type { JSX } from "react";

function confirmElement(onConfirm: () => void, disabled = false): JSX.Element {
  return (
    <ConfirmButton
      label="Reset Tree"
      confirmLabel="Confirm Reset?"
      disabled={disabled}
      onConfirm={onConfirm}
    />
  );
}

describe(ConfirmButton, () => {
  it("cancels an armed confirmation when Escape is pressed", () => {
    const onConfirm = vi.fn<() => void>();
    render(confirmElement(onConfirm));

    fireEvent.click(screen.getByRole("button", { name: "Reset Tree" }));
    expect(screen.getByRole("button", { name: "Confirm Reset?" })).toBeInstanceOf(
      HTMLButtonElement,
    );

    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("button", { name: "Confirm Reset?" })).toBeNull();
    expect(screen.getByRole("button", { name: "Reset Tree" })).toBeInstanceOf(HTMLButtonElement);
    expect(onConfirm).not.toHaveBeenCalled();
  });

  it("resets an armed confirmation when disabled becomes true", () => {
    const onConfirm = vi.fn<() => void>();
    const { rerender } = render(confirmElement(onConfirm, false));

    fireEvent.click(screen.getByRole("button", { name: "Reset Tree" }));
    expect(screen.getByRole("button", { name: "Confirm Reset?" })).toBeInstanceOf(
      HTMLButtonElement,
    );

    rerender(confirmElement(onConfirm, true));
    const resetButton = screen.getByRole<HTMLButtonElement>("button", { name: "Reset Tree" });
    expect(resetButton.disabled).toBe(true);

    rerender(confirmElement(onConfirm, false));
    expect(screen.queryByRole("button", { name: "Confirm Reset?" })).toBeNull();
  });
});
