// Socket counts and item IDs read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { abyssalSocketCountOf, abyssalSocketsByParent } from "./abyssal-sockets";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { ItemView } from "../../../backend/types";
import { PaperDoll } from "./PaperDoll";
import { parseMockItemCraftState } from "../../../backend/mock-build/item-controls";

const STYGIAN_RAW = "Rarity: RARE\nGlyph Cord\nStygian Vise\nHas 1 Abyssal Socket\n+40 to Strength";
const HELMET_RAW = "Rarity: RARE\nDusk Cowl\nHubris Circlet\nSockets: B-B A";
const EYE_RAW = "Rarity: RARE\nGrim Eye\nMurderous Eye Jewel\n+20 to maximum Life";

function equipped(slot: string, raw: string, id: number): ItemView {
  const craft = parseMockItemCraftState("poe1", raw);
  return {
    active: true,
    craft_state: craft,
    id,
    raw,
    slot,
    title: `${craft.name} — ${craft.base_name}`,
  };
}

const ITEMS: readonly ItemView[] = [
  equipped("Belt", STYGIAN_RAW, 1),
  equipped("Belt Abyssal Socket 1", EYE_RAW, 2),
  equipped("Helmet", HELMET_RAW, 3),
  equipped("Gloves Abyssal Socket 2", EYE_RAW, 4),
];

function lightpoacherVariant(selected: number): string {
  return [
    "Rarity: UNIQUE",
    "Lightpoacher",
    "Great Crown",
    "Variant: Pre 3.10.0 (1 Abyssal Socket)",
    "Variant: Pre 3.10.0 (2 Abyssal Sockets)",
    "Variant: Current (1 Abyssal Socket)",
    "Variant: Current (2 Abyssal Sockets)",
    `Selected Variant: ${selected}`,
    "{variant:1,3}Has 1 Abyssal Socket",
    "{variant:2,4}Has 2 Abyssal Sockets",
  ].join("\n");
}

function wraithlordVariant(selected: number): string {
  return [
    "Rarity: UNIQUE",
    "Wraithlord",
    "Bone Circlet",
    "Variant: Pre 3.24.0",
    "Variant: Pre 3.25.0",
    "Variant: Current",
    `Selected Variant: ${selected}`,
    "{variant:3}Has 4 Abyssal Sockets",
  ].join("\n");
}

function renderDoll(): ReturnType<typeof vi.fn<(slot: string) => void>> {
  const onSelect = vi.fn<(slot: string) => void>();
  render(
    <PaperDoll
      game="poe1"
      items={ITEMS}
      selected={undefined}
      useSecondWeaponSet={false}
      onSelect={onSelect}
      onToggleFlask={vi.fn<(slot: string) => Promise<boolean>>()}
    />,
  );
  return onSelect;
}

describe("abyssal socket sub-slots", () => {
  it("counts abyssal sockets from modifiers and A sockets", () => {
    expect(
      [
        STYGIAN_RAW,
        "Rarity: UNIQUE\nDarkness Enthroned\nFine Belt\n{crafted}Has 2 Abyssal Sockets",
        HELMET_RAW,
        "Rarity: RARE\nPlain Cord\nLeather Belt",
        "Rarity: RARE\nOdd\nVaal Regalia\nHas 9 Abyssal Sockets",
        "Rarity: RARE\nLowercase\nHubris Circlet\nSockets: B-a",
      ].map((raw) => abyssalSocketCountOf(raw)),
    ).toStrictEqual([1, 2, 1, 0, 6, 0]);
  });

  it("respects Selected Variant on multi-variant uniques and sums additive modifiers", () => {
    const additive = [
      "Rarity: RARE",
      "Hollow Cord",
      "Stygian Vise",
      "Implicits: 1",
      "Has 1 Abyssal Socket",
      "Has 1 Abyssal Socket",
    ].join("\n");

    expect([
      abyssalSocketCountOf(lightpoacherVariant(1)),
      abyssalSocketCountOf(lightpoacherVariant(2)),
      abyssalSocketCountOf(wraithlordVariant(1)),
      abyssalSocketCountOf(wraithlordVariant(3)),
      abyssalSocketCountOf(additive),
    ]).toStrictEqual([1, 2, 0, 4, 2]);
  });

  it("lists PoE 1 socket slots from item text and from equipped abyss jewels only", () => {
    const sockets = abyssalSocketsByParent("poe1", ITEMS);
    expect(Object.fromEntries(sockets)).toStrictEqual({
      Belt: ["Belt Abyssal Socket 1"],
      Gloves: ["Gloves Abyssal Socket 1", "Gloves Abyssal Socket 2"],
      Helmet: ["Helmet Abyssal Socket 1"],
    });
    expect(abyssalSocketsByParent("poe2", ITEMS).size).toBe(0);
  });

  it("renders filled and empty socket chips that select their slot", () => {
    const onSelect = renderDoll();
    const gloves = screen.getByRole("group", { name: "Gloves abyssal sockets" });
    const labels = within(gloves)
      .getAllByRole("button")
      .map((chip) => chip.getAttribute("aria-label"));
    expect(labels).toStrictEqual([
      "Gloves Abyssal Socket 1: empty",
      "Gloves Abyssal Socket 2: Grim Eye — Murderous Eye Jewel",
    ]);
    fireEvent.click(within(gloves).getByRole("button", { name: /Socket 1: empty$/u }));
    expect(onSelect).toHaveBeenCalledWith("Gloves Abyssal Socket 1");
    expect(screen.queryByRole("group", { name: "Other slots" })).toBeNull();
  });

  it("shows the socketed jewel card on hover and marks the chip as filled", () => {
    renderDoll();
    const chip = screen.getByRole("button", { name: /^Belt Abyssal Socket 1: Grim Eye/u });
    expect(chip.className).toContain("doll-abyssal-socket-filled");
    fireEvent.mouseEnter(chip);
    expect(within(screen.getByRole("tooltip")).getByText("Grim Eye")).toBeDefined();
    fireEvent.mouseLeave(chip);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });
});
