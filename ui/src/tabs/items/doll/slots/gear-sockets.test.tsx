// Socket counts and item IDs read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { Game, ItemView } from "../../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import {
  gearSocketCountOf,
  mockGearSocketSlots,
} from "../../../../backend/mock-build/items/gear-sockets";
import type { JSX } from "react";
import { PaperDoll } from "../PaperDoll";
import { gearSocketsByParent } from "./gear-sockets";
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

const GEAR_SLOTS = ["Helmet", "Gloves", "Belt", "Belt Abyssal Socket 1", "Helmet Abyssal Socket 1"];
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

interface DollData {
  readonly game: Game;
  readonly items: readonly ItemView[];
  readonly slots: readonly string[];
}

function doll(
  { game, items, slots }: DollData,
  onSelect: (slot: string) => void = vi.fn<(slot: string) => void>(),
): JSX.Element {
  return (
    <PaperDoll
      game={game}
      slots={slots}
      items={items}
      selectedSlot=""
      useSecondWeaponSet={false}
      onSelect={onSelect}
      onToggleFlask={vi.fn<(slot: string) => Promise<boolean>>()}
    />
  );
}

function renderDoll(): ReturnType<typeof vi.fn<(slot: string) => void>> {
  const onSelect = vi.fn<(slot: string) => void>();
  render(doll({ game: "poe1", items: ITEMS, slots: GEAR_SLOTS }, onSelect));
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

  it("lists PoE 1 socket slots from the available parent item", () => {
    const sockets = gearSocketsByParent(mockGearSocketSlots("poe1", ITEMS));
    expect(Object.fromEntries(sockets)).toStrictEqual({
      Belt: ["Belt Abyssal Socket 1"],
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
    const sockets = gearSocketsByParent(mockGearSocketSlots("poe2", [ring, body]));
    expect(Object.fromEntries(sockets)).toStrictEqual({
      "Body Armour": ["Body Armour Jewel Socket 1", "Body Armour Jewel Socket 2"],
      "Ring 1": ["Ring 1 Jewel Socket 1"],
    });
  });

  it("renders filled and empty socket chips that select their slot", () => {
    const onSelect = renderDoll();
    const helmet = screen.getByRole("group", { name: "Helmet abyssal sockets" });
    expect(screen.queryByRole("group", { name: "Gloves abyssal sockets" })).toBeNull();
    const empty = within(helmet).getByRole("button", { name: "Helmet Abyssal Socket 1: empty" });
    fireEvent.click(empty);
    expect(onSelect).toHaveBeenCalledWith("Helmet Abyssal Socket 1");
    expect(screen.queryByRole("group", { name: "Other slots" })).toBeNull();
  });

  it("hides a saved PoE 2 jewel when the backend removes its socket", () => {
    const parent = equipped("Body Armour", "Rarity: NORMAL\nSleek Jacket", 1);
    const slot = "Body Armour Jewel Socket 1";
    const items = [parent, equipped(slot, "Rarity: RARE\nDusk Stone\nEmerald", 2)];
    const { rerender } = render(doll({ game: "poe2", items, slots: ["Body Armour", slot] }));
    expect(
      screen.getByRole("button", { name: /^Body Armour Jewel Socket 1: Dusk Stone/u }),
    ).toBeDefined();
    rerender(doll({ game: "poe2", items, slots: ["Body Armour"] }));
    expect(screen.queryByRole("button", { name: /^Body Armour Jewel Socket 1:/u })).toBeNull();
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
