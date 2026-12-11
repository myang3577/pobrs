// Socket counts and item IDs read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { gearSocketCountOf, gearSocketsByParent } from "./gear-sockets";
import type { ItemView } from "../../../../backend/types";
import { PaperDoll } from "../PaperDoll";
import { parseMockItemCraftState } from "../../../../backend/mock-build/item-controls";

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

const GEAR_SLOTS = ["Helmet", "Gloves", "Belt"];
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
      slots={GEAR_SLOTS}
      items={ITEMS}
      selectedSlot=""
      useSecondWeaponSet={false}
      onSelect={onSelect}
      onToggleFlask={vi.fn<(slot: string) => Promise<boolean>>()}
    />,
  );
  return onSelect;
}

describe("gear socket sub-slots", () => {
  it("counts abyssal sockets from modifiers and A sockets", () => {
    expect(
      [
        STYGIAN_RAW,
        "Rarity: UNIQUE\nDarkness Enthroned\nFine Belt\n{crafted}Has 2 Abyssal Sockets",
        HELMET_RAW,
        "Rarity: RARE\nPlain Cord\nLeather Belt",
        "Rarity: RARE\nOdd\nVaal Regalia\nHas 9 Abyssal Sockets",
        "Rarity: RARE\nLowercase\nHubris Circlet\nSockets: B-a",
      ].map((raw) => gearSocketCountOf("poe1", raw)),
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
      gearSocketCountOf("poe1", lightpoacherVariant(1)),
      gearSocketCountOf("poe1", lightpoacherVariant(2)),
      gearSocketCountOf("poe1", wraithlordVariant(1)),
      gearSocketCountOf("poe1", wraithlordVariant(3)),
      gearSocketCountOf("poe1", additive),
    ]).toStrictEqual([1, 2, 0, 4, 2]);
  });

  it("lists PoE 1 socket slots from item text and from equipped abyss jewels only", () => {
    const sockets = gearSocketsByParent("poe1", ITEMS);
    expect(Object.fromEntries(sockets)).toStrictEqual({
      Belt: ["Belt Abyssal Socket 1"],
      Gloves: ["Gloves Abyssal Socket 1", "Gloves Abyssal Socket 2"],
      Helmet: ["Helmet Abyssal Socket 1"],
    });
  });

  it("lists PoE 2 jewel socket slots from the sockets line, also on rings", () => {
    const ring = equipped(
      "Ring 1",
      "Rarity: UNIQUE\nGrip of Kulemak\nAbyssal Signet\nSockets: J",
      1,
    );
    const body = equipped("Body Armour", "Rarity: RARE\nDusk\nSacred Vestments\nSockets: S J J", 2);
    expect(Object.fromEntries(gearSocketsByParent("poe2", [ring, body]))).toStrictEqual({
      "Body Armour": ["Body Armour Jewel Socket 1", "Body Armour Jewel Socket 2"],
      "Ring 1": ["Ring 1 Jewel Socket 1"],
    });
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
    expect(chip.className).toContain("doll-gear-socket-filled");
    fireEvent.mouseEnter(chip);
    expect(within(screen.getByRole("tooltip")).getByText("Grim Eye")).toBeDefined();
    fireEvent.mouseLeave(chip);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });
});
