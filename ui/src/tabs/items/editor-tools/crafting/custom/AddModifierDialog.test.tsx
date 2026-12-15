// The mock pools answer at once; IPC numbers read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, typescript/require-await */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import type { AffixQuery, ItemAffixPool } from "../../../../../backend/types";
import { BENCH_LIFE, LIFE, STRENGTH, ringPool } from "../affix/affix-slot-fixture";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { AddModifierDialog } from "./AddModifierDialog";

const GROUPS = [LIFE, BENCH_LIFE, STRENGTH];

function renderDialog(crafted: boolean): {
  readonly onApplyAffix: ReturnType<
    typeof vi.fn<(itemId: number, request: unknown) => Promise<boolean>>
  >;
  readonly onPatch: ReturnType<typeof vi.fn<(patch: unknown) => Promise<boolean>>>;
  readonly onClose: ReturnType<typeof vi.fn<() => void>>;
} {
  const onApplyAffix = vi.fn<(itemId: number, request: unknown) => Promise<boolean>>();
  onApplyAffix.mockResolvedValue(true);
  const onPatch = vi.fn<(patch: unknown) => Promise<boolean>>().mockResolvedValue(true);
  const onClose = vi.fn<() => void>();
  const pools = vi
    .fn<(itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>>()
    .mockImplementation(async (_itemId, query) =>
      ringPool(
        GROUPS.filter(
          (group) =>
            (query?.source === undefined || group.source === query.source) &&
            (query?.affix_type === undefined || group.affix_type === query.affix_type),
        ),
      ),
    );
  render(
    <AddModifierDialog
      game="poe1"
      itemId={7}
      crafted={crafted}
      disabled={false}
      availableItemAffixes={pools}
      onApplyAffix={onApplyAffix}
      onPatch={onPatch}
      onClose={onClose}
    />,
  );
  return { onApplyAffix, onClose, onPatch };
}

async function add(): Promise<void> {
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    await Promise.resolve();
  });
}

describe(AddModifierDialog, () => {
  it("adds a bench craft of the first source as a crafted modifier", async () => {
    const { onApplyAffix, onClose } = renderDialog(false);
    const dialog = screen.getByRole("dialog", { name: "Add Modifier to Item" });
    const source = within(dialog).getByLabelText<HTMLSelectElement>("Source:");
    await vi.waitFor(() => {
      expect(
        within(source)
          .getAllByRole("option")
          .map((option) => option.textContent),
      ).toStrictEqual(["Crafting Bench", "Essence", "Prefix", "Suffix", "Custom"]);
    });
    expect(screen.getByText("Sort by:")).toBeDefined();
    await vi.waitFor(() => {
      expect(screen.getByLabelText<HTMLSelectElement>("Modifier:").value).toBe("MasterLife");
    });
    await add();
    expect(onApplyAffix).toHaveBeenCalledWith(7, { affix_id: "MasterLife", tag: undefined });
    expect(onClose.mock.calls).toStrictEqual([[]]);
  });

  it("adds a prefix tier as a custom modifier and the text of a custom modifier", async () => {
    const { onApplyAffix, onPatch } = renderDialog(false);
    const source = await screen.findByLabelText<HTMLSelectElement>("Source:");
    await vi.waitFor(() => {
      expect(source.options).toHaveLength(5);
    });
    fireEvent.change(source, { target: { value: "prefix" } });
    await vi.waitFor(() => {
      expect(screen.getByLabelText<HTMLSelectElement>("Modifier:").value).toBe("Life9");
    });
    fireEvent.change(screen.getByLabelText("Modifier:"), { target: { value: "Life8" } });
    await add();
    expect(onApplyAffix).toHaveBeenCalledWith(7, { affix_id: "Life8", tag: "custom" });

    fireEvent.change(source, { target: { value: "custom" } });
    expect(screen.queryByText("Sort by:")).toBeNull();
    fireEvent.change(screen.getByLabelText("Modifier:"), { target: { value: " +5 to Strength " } });
    await add();
    expect(onPatch).toHaveBeenCalledWith({ add_mod: { tag: "custom", text: "+5 to Strength" } });
  });

  it("has no Prefix or Suffix source for a crafted item", async () => {
    renderDialog(true);
    const source = await screen.findByLabelText<HTMLSelectElement>("Source:");
    await vi.waitFor(() => {
      expect(
        within(source)
          .getAllByRole("option")
          .map((option) => option.getAttribute("value")),
      ).toStrictEqual(["master", "essence", "custom"]);
    });
  });
});
