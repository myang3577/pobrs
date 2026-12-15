// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import type { FoulbornMod, ItemRollableMod } from "../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { ModRangeControls } from "./ModRangeControls";

const ROLLS: readonly ItemRollableMod[] = [
  {
    line_id: 1,
    range: 0.5,
    range_from_value: false,
    text: "+(40-80) to maximum Life",
    uses_legacy_mod_range: false,
  },
  {
    line_id: 2,
    range: 0.25,
    range_from_value: false,
    text: "+(10-20) to Strength",
    uses_legacy_mod_range: false,
  },
];

const FOULBORN: readonly FoulbornMod[] = [
  { active: false, mutated: "+(30-40) to Dexterity", original: "+(10-20) to Strength" },
  { active: true, mutated: "Gain 5 Rage on Hit", original: "Gain 1 Rage on Hit" },
];

type Patch = (patch: unknown) => Promise<boolean>;

function renderControls(): ReturnType<typeof vi.fn<Patch>> {
  const onPatch = vi.fn<Patch>().mockResolvedValue(true);
  render(
    <ModRangeControls
      itemId={7}
      mods={ROLLS}
      foulborn={FOULBORN}
      disabled={false}
      onSetModRange={vi.fn<() => Promise<boolean>>()}
      onPatch={onPatch}
    />,
  );
  return onPatch;
}

describe(ModRangeControls, () => {
  it("lists each line with a roll or a Foulborn form once in one drop-down", () => {
    renderControls();
    const line = screen.getByLabelText<HTMLSelectElement>("Modifier line");
    expect(
      within(line)
        .getAllByRole("option")
        .map((option) => option.textContent),
    ).toStrictEqual(["+(40-80) to maximum Life", "+(10-20) to Strength", "Gain 5 Rage on Hit"]);
    expect(screen.queryByRole("checkbox", { name: "Foulborn" })).toBeNull();
    expect(screen.getByLabelText<HTMLInputElement>("Modifier roll").value).toBe("50");
  });

  it("shows the Foulborn box and the roll of the chosen line", () => {
    const onPatch = renderControls();
    const line = screen.getByLabelText("Modifier line");

    fireEvent.change(line, { target: { value: "1" } });
    expect(screen.getByLabelText<HTMLInputElement>("Modifier roll").value).toBe("25");
    fireEvent.click(screen.getByRole("checkbox", { name: "Foulborn" }));
    expect(onPatch).toHaveBeenLastCalledWith({ foulborn: { active: true, index: 0 } });

    fireEvent.change(line, { target: { value: "2" } });
    expect(screen.queryByLabelText("Modifier roll")).toBeNull();
    const box = screen.getByRole<HTMLInputElement>("checkbox", { name: "Foulborn" });
    expect(box.checked).toBe(true);
    fireEvent.click(box);
    expect(onPatch).toHaveBeenLastCalledWith({ foulborn: { active: false, index: 1 } });
  });
});
