// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */

import type {
  BuildItemView,
  BuildView,
  ItemControlsMeta,
  VariantSlot,
} from "../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { VariantControl } from "./VariantControl";
import { createMockClient } from "../../../backend/mock-backend";
import { saveItemText } from "../../../testing/fixtures/display-item";

const CONTROLS: ItemControlsMeta = {
  alt_variants: [
    {
      options: [
        { id: 1, label: "Fire" },
        { id: 2, label: "Cold" },
      ],
      selected: 1,
      slot: 1,
    },
    {
      options: [
        { id: 1, label: "Fire" },
        { id: 2, label: "Cold" },
      ],
      selected: 2,
      slot: 2,
    },
  ],
  base_variant: {
    options: [
      { id: 1, label: "Base A" },
      { id: 2, label: "Base B" },
    ],
    selected: 1,
    slot: 0,
  },
  compatible_runes: [],
  has_alt_variants: true,
  has_base_variants: true,
  rollable_mods: [],
  rune_sockets: 0,
  runes: [],
  selected_variant: 1,
  uses_variant_groups: false,
  variant_options: [
    { id: 1, label: "Fire" },
    { id: 2, label: "Cold" },
  ],
  version: {
    options: [
      { id: 1, label: "Pre 3.16.0" },
      { id: 2, label: "Current" },
    ],
    selected: 2,
    slot: 0,
  },
};

describe(VariantControl, () => {
  it("renders interactive version, primary, alt 1-5, and PoE 2 base variant dropdowns", () => {
    const onSetVariant = vi
      .fn<(itemId: number, variant: number) => Promise<boolean>>()
      .mockResolvedValue(true);
    const onSetVariantSlot = vi
      .fn<(itemId: number, slot: VariantSlot, variantId: number) => Promise<boolean>>()
      .mockResolvedValue(true);

    render(
      <VariantControl
        itemId={7}
        controls={CONTROLS}
        disabled={false}
        onSetVariant={onSetVariant}
        onSetVariantSlot={onSetVariantSlot}
      />,
    );

    fireEvent.change(screen.getByLabelText("Primary item variant"), { target: { value: "2" } });
    expect(onSetVariant).toHaveBeenCalledWith(7, 2);
    fireEvent.change(screen.getByLabelText("Alt Variant"), { target: { value: "2" } });
    expect(onSetVariantSlot).toHaveBeenCalledWith(7, { alt: 1 }, 2);
    fireEvent.change(screen.getByLabelText("Alt Variant 2"), { target: { value: "1" } });
    expect(onSetVariantSlot).toHaveBeenCalledWith(7, { alt: 2 }, 1);
    fireEvent.change(screen.getByLabelText("Base item variant"), { target: { value: "2" } });
    expect(onSetVariantSlot).toHaveBeenCalledWith(7, "base", 2);
    fireEvent.change(screen.getByLabelText("Item version"), { target: { value: "1" } });
    expect(onSetVariantSlot).toHaveBeenCalledWith(7, "version", 1);
  });
});

function findItem(build: BuildView, itemId: number): BuildItemView {
  const item = build.all_items.find((entry) => entry.id === itemId);
  if (item === undefined) {
    throw new Error(`item ${itemId} is missing`);
  }
  return item;
}

const MOCK_VARIANT_ITEM = [
  "Rarity: UNIQUE",
  "Ash Mantle",
  "Expert Silk Robe",
  "Variant: Fire",
  "Variant: Cold",
  "Has Alt Variant: true",
  "Base Variant: Base A",
  "Base Variant: Base B",
  "Selected Variant: 1",
  "Selected Alt Variant: 1",
  "Selected Base Variant: 1",
  "Sockets: S S",
  "Implicits: 0",
  "{variant:1}{range:0.5}+(30-70) to maximum Life",
  "{variant:2}{range:0.5}+(15-35) to Energy Shield",
].join("\n");

async function mockClientWithControlItem(): Promise<{
  readonly client: ReturnType<typeof createMockClient>;
  readonly itemId: number;
}> {
  const client = createMockClient();
  await client.loadGameData("poe2", "/mock/poe2");
  await client.importBuild("<PathOfBuilding2/>", "new");
  const added = await client.addItem(MOCK_VARIANT_ITEM);
  const item = added.all_items.at(-1);
  if (item === undefined) {
    throw new Error("the added item is missing");
  }
  return { client, itemId: item.id };
}

describe("mock backend item controls and undo", () => {
  it("lists runes for PoE 2 only", async () => {
    const { client } = await mockClientWithControlItem();
    const runes = await client.listRunes("poe2");
    expect(runes.map((rune) => rune.name)).toContain("Desert Rune");
    await expect(client.listRunes("poe1")).resolves.toStrictEqual([]);
  });

  it("sockets a rune and updates a roll by item ID", async () => {
    const { client, itemId } = await mockClientWithControlItem();
    const socketed = await client.setItemRune(itemId, 0, "Desert Rune");
    expect(findItem(socketed, itemId).controls.runes).toStrictEqual(["Desert Rune", null]);
    const rolled = await client.setItemModRange(itemId, 1, 1);
    expect(findItem(rolled, itemId).controls.rollable_mods[0]?.range).toBe(1);
  });

  it("switches primary, alt, and base variants and undoes", async () => {
    const { client, itemId } = await mockClientWithControlItem();
    const switched = await client.setItemVariant(itemId, 2);
    expect(findItem(switched, itemId).controls.selected_variant).toBe(2);
    const altSwitched = await client.setItemVariantSlot(itemId, { alt: 1 }, 2);
    expect(findItem(altSwitched, itemId).controls.alt_variants[0]?.selected).toBe(2);
    const baseSwitched = await client.setItemVariantSlot(itemId, "base", 2);
    expect(findItem(baseSwitched, itemId).controls.base_variant?.selected).toBe(2);
    const undone = await client.undoBuild();
    expect(findItem(undone, itemId).controls.base_variant?.selected).toBe(1);
  });

  it("switches the item version", async () => {
    const { client, itemId } = await mockClientWithControlItem();
    const versioned = await saveItemText(
      client,
      itemId,
      "Rarity: UNIQUE\nEber\nHat\nVersion: Pre 3.5.0\nVersion: Current\nImplicits: 0",
    );
    expect(findItem(versioned, itemId).controls.version?.selected).toBe(2);
    const switched = await client.setItemVariantSlot(itemId, "version", 1);
    expect(findItem(switched, itemId).controls.version?.selected).toBe(1);
  });
});
