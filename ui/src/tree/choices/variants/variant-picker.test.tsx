// Effect IDs read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { NodeVariantView } from "../../../backend/types";
import { VariantPicker } from "./VariantPicker";

const VARIANTS: readonly NodeVariantView[] = [
  { effect_id: 1, name: "Sturdy", stats: ["+10 to Armour"] },
  { effect_id: 2, name: "Swift", stats: ["5% increased Movement Speed"] },
  { effect_id: 3, name: "Swift", stats: ["10% increased Evasion"] },
];

function renderPicker(chosen?: number): {
  readonly onChoose: ReturnType<typeof vi.fn<(effectId: number) => void>>;
  readonly onClose: ReturnType<typeof vi.fn<() => void>>;
} {
  const onChoose = vi.fn<(effectId: number) => void>();
  const onClose = vi.fn<() => void>();
  render(
    <VariantPicker
      nodeName="Choice"
      variants={VARIANTS}
      chosen={chosen}
      onChoose={onChoose}
      onClose={onClose}
    />,
  );
  return { onChoose, onClose };
}

describe("variant popup", () => {
  it("lists the variants in a drop-down that selects the chosen one", () => {
    renderPicker(2);
    const popup = screen.getByRole("dialog", { name: "Choose Choice" });
    const select = within(popup).getByRole<HTMLSelectElement>("combobox", { name: "Variant" });
    expect([...select.options].map((option) => option.text)).toStrictEqual([
      "Sturdy",
      "Swift: 5% increased Movement Speed",
      "Swift: 10% increased Evasion",
    ]);
    expect(select.value).toBe("2");
    expect(
      within(popup)
        .getAllByRole("button")
        .map((button) => button.textContent),
    ).toStrictEqual(["Allocate", "Cancel"]);
  });

  it("allocates the selected variant and cancels without a choice", () => {
    const first = renderPicker();
    fireEvent.change(screen.getByRole("combobox", { name: "Variant" }), {
      target: { value: "3" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Allocate" }));
    expect(first.onChoose).toHaveBeenCalledWith(3);

    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(first.onClose.mock.calls).toStrictEqual([[]]);
    expect(first.onChoose.mock.calls).toStrictEqual([[3]]);
  });
});
