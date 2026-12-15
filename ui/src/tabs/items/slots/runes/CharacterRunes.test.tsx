import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { CharacterRuneSlot } from "../../../../backend/types";
import { CharacterRunes } from "./CharacterRunes";

const NO_SLOTS: readonly CharacterRuneSlot[] = [];
const SLOTS = [
  {
    options: [
      { lines: ["+14% to Fire Resistance"], name: "Desert Rune" },
      { lines: ["+14% to Cold Resistance"], name: "Glacial Rune" },
    ],
    rune: "Desert Rune",
    slot: "Helmet Rune #1",
  },
  { options: [], rune: "Iron Rune", slot: "Boots Rune #1" },
];

describe(CharacterRunes, () => {
  it("labels the rune slots like upstream", () => {
    render(<CharacterRunes slots={SLOTS} onSetRune={vi.fn<() => Promise<boolean>>()} />);
    expect(screen.getByText("Helmet Rune 1:")).toBeDefined();
    expect(screen.getByText("Boots Rune 1:")).toBeDefined();
  });

  it("shows the rune of each slot, and sets or empties a slot", () => {
    const onSetRune = vi
      .fn<(slot: string, runeName: string | null) => Promise<boolean>>()
      .mockResolvedValue(true);
    render(<CharacterRunes slots={SLOTS} onSetRune={onSetRune} />);
    const helmet = screen.getByRole<HTMLSelectElement>("combobox", { name: "Helmet Rune 1" });
    expect(
      within(helmet)
        .getAllByRole("option")
        .map((option) => option.textContent),
    ).toStrictEqual([
      "None",
      "Desert Rune — +14% to Fire Resistance",
      "Glacial Rune — +14% to Cold Resistance",
    ]);
    expect(helmet.value).toBe("Desert Rune");
    expect(screen.getByText("Iron Rune (does not fit)")).toBeDefined();
    fireEvent.change(helmet, { target: { value: "Glacial Rune" } });
    fireEvent.change(helmet, { target: { value: "" } });
    expect(onSetRune.mock.calls).toStrictEqual([
      ["Helmet Rune #1", "Glacial Rune"],
      // oxlint-disable-next-line unicorn/no-null -- The IPC payload is null.
      ["Helmet Rune #1", null],
    ]);
  });

  it("shows nothing when the character has no rune slots", () => {
    render(<CharacterRunes slots={NO_SLOTS} onSetRune={vi.fn<() => Promise<boolean>>()} />);
    expect(screen.queryByRole("group", { name: "Character runes" })).toBeNull();
  });
});
