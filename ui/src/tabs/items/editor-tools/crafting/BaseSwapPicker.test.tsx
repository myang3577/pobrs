import type { BaseItemOption, ItemCraftPatch } from "../../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { BaseSwapPicker } from "./BaseSwapPicker";
import { ringBase } from "../../base-picker/base-item-fixture";

const FIRE = ringBase("Two-Stone Ring", {
  base_type_id: "Ring13a",
  label: "Two-Stone Ring (Fire)",
});
const COLD = ringBase("Two-Stone Ring", {
  base_type_id: "Ring13b",
  label: "Two-Stone Ring (Cold)",
});

const listBaseItems = vi
  .fn<() => Promise<readonly BaseItemOption[]>>()
  .mockResolvedValue([FIRE, COLD, ringBase("Iron Ring")]);

describe(BaseSwapPicker, () => {
  it("names the base id only for a base that shares its name", async () => {
    const onSelectBase = vi
      .fn<(patch: ItemCraftPatch) => Promise<boolean>>()
      .mockResolvedValue(false);
    render(
      <BaseSwapPicker
        game="poe2"
        loaded
        currentBase="Two-Stone Ring"
        disabled={false}
        listBaseItems={listBaseItems}
        onSelectBase={onSelectBase}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Swap base" }));
    fireEvent.click(await screen.findByRole("button", { name: /Two-Stone Ring \(Cold\)/u }));
    fireEvent.click(screen.getByRole("button", { name: /Iron Ring/u }));
    expect(onSelectBase.mock.calls).toStrictEqual([
      [{ base_name: "Two-Stone Ring", base_type_id: "Ring13b" }],
      [{ base_name: "Iron Ring" }],
    ]);
  });
});
