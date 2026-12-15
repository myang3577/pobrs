// Item and set IDs read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { BuildView } from "../../backend/types";
import { SetDropdown } from "./SetDropdown";
import { demoBuild } from "../../backend/mock-demo";
import { itemSetTooltip } from "./ItemSetTooltip";

const SETS = [
  { id: 1, slots: [], title: "Default" },
  { id: 2, slots: [], title: "Mapping" },
];

function titled(id: number, title: string): BuildView["all_items"][number] {
  const [base] = demoBuild("poe1", false).all_items;
  if (base === undefined) {
    throw new Error("the demo build has no items");
  }
  return { ...base, id, title };
}

const BUILD: BuildView = {
  ...demoBuild("poe1", false),
  all_items: [titled(1, "Doom Bite"), titled(2, "Swap Axe"), titled(3, "Glyph Cord")],
  item_set_slots: {
    1: { Belt: 3, "Ring 1": 1, "Weapon 1 Swap": 2 },
    2: {},
  },
  item_sets: SETS,
};

function tooltipOf(id: number): ReturnType<typeof itemSetTooltip> {
  return itemSetTooltip(BUILD, id);
}

function renderDropdown(disabled: boolean): void {
  render(
    <SetDropdown
      label="Item set:"
      active={1}
      closedTooltip={false}
      disabled={disabled}
      sets={SETS}
      onManageSpecs={undefined}
      onSelect={vi.fn<(id: number) => Promise<boolean>>().mockResolvedValue(true)}
      renderTooltip={tooltipOf}
    />,
  );
}

describe(itemSetTooltip, () => {
  it("lists the items of a set in slot order with upstream slot labels", () => {
    render(<div role="tooltip">{tooltipOf(1)}</div>);
    const lines = screen.getAllByText(/^[\w ]+#?\d*: /u).map((line) => line.textContent);
    expect(lines).toStrictEqual(["Weapon 1: Swap Axe", "Ring 1: Doom Bite", "Belt: Glyph Cord"]);
  });

  it("lists PoE 2 items by slot name", () => {
    const build: BuildView = {
      ...BUILD,
      game: "poe2",
      item_set_slots: { 1: { "Ring 1 Jewel Socket 1": 3, "Weapon 1": 1, "Weapon 1 Swap": 2 } },
    };
    render(<div role="tooltip">{itemSetTooltip(build, 1)}</div>);
    const lines = screen.getAllByText(/^[\w ]+: /u).map((line) => line.textContent);
    expect(lines).toStrictEqual([
      "Weapon 1: Doom Bite",
      "Weapon 1 Swap: Swap Axe",
      "Ring 1 Jewel Socket 1: Glyph Cord",
    ]);
  });

  it("shows the items of a set only for the hovered entry of the open list", () => {
    renderDropdown(false);
    const button = screen.getByRole("combobox", { name: "Item set:" });
    fireEvent.mouseEnter(button);
    expect(screen.queryByRole("tooltip")).toBeNull();
    fireEvent.click(button);
    fireEvent.mouseOver(screen.getByRole("option", { name: "Default" }));
    expect(within(screen.getByRole("tooltip")).getByText("Ring 1: Doom Bite")).toBeDefined();
    fireEvent.mouseOver(screen.getByRole("option", { name: "Mapping" }));
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("disables the drop-down without a tooltip when the build has one set", () => {
    renderDropdown(true);
    const button = screen.getByRole<HTMLButtonElement>("combobox", { name: "Item set:" });
    expect(button.disabled).toBe(true);
    fireEvent.mouseEnter(button);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });
});
