// Test values are small literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import type { FoulbornMod } from "../../../../../backend/types";
import { FoulbornSection } from "./FoulbornSection";

const MODS: readonly FoulbornMod[] = [
  { active: false, mutated: "+50 to Dexterity", original: "+50 to Strength" },
  { active: true, mutated: "Gain 5 Rage on Hit", original: "Gain 1 Rage on Hit" },
];

const NO_MODS: readonly FoulbornMod[] = [];

describe(FoulbornSection, () => {
  it("shows which modifiers of the unique item have their Foulborn form", () => {
    render(
      <FoulbornSection mods={MODS} disabled={false} onPatch={vi.fn<() => Promise<boolean>>()} />,
    );

    expect(screen.getByLabelText<HTMLInputElement>("+50 to Dexterity").checked).toBe(false);
    expect(screen.getByLabelText<HTMLInputElement>("Gain 5 Rage on Hit").checked).toBe(true);
  });

  it("sets and removes the Foulborn form of a modifier", () => {
    const onPatch = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
    render(<FoulbornSection mods={MODS} disabled={false} onPatch={onPatch} />);

    fireEvent.click(screen.getByLabelText("+50 to Dexterity"));
    fireEvent.click(screen.getByLabelText("Gain 5 Rage on Hit"));

    expect(onPatch).toHaveBeenNthCalledWith(1, { foulborn: { active: true, index: 0 } });
    expect(onPatch).toHaveBeenNthCalledWith(2, { foulborn: { active: false, index: 1 } });
  });

  it("shows nothing for an item without Foulborn forms", () => {
    const { container } = render(
      <FoulbornSection mods={NO_MODS} disabled={false} onPatch={vi.fn<() => Promise<boolean>>()} />,
    );

    expect(container.childElementCount).toBe(0);
  });
});
