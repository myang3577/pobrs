// Test bodies read as one sequence of user steps. Node IDs and indexes read clearer as literals.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { currentBuild, renderLoadedPoe1 } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../../backend/types";
import { compareWithChanged } from "../test-helpers";
import { demoBuild } from "../../../backend/mock-demo";
import { equipmentRows } from "./item-rows";
import { saveSlotItemText } from "../../../testing/fixtures/display-item";

const LOOP = "Rarity: RARE\nGale Loop\nSteel Ring\n+20 to Strength\n+5 to Dexterity";
const JEWEL = "Rarity: UNIQUE\nLioneye's Fall\nViridian Jewel\nRadius: Medium\n+1 to Strength";
const ONE_COPY = 1;
const TWO_COPIES = 2;

async function ringTitle(client: IpcClient): Promise<string | undefined> {
  const build = await currentBuild(client);
  return build.items.find((item) => item.slot === "Ring 1")?.title;
}

async function itemCount(client: IpcClient): Promise<number> {
  const build = await currentBuild(client);
  return build.all_items.length;
}

async function openItems(): Promise<IpcClient> {
  const client = await renderLoadedPoe1();
  await compareWithChanged(client, async (changed) => saveSlotItemText(changed, "Ring 1", LOOP));
  const views = screen.getByRole("tablist", { name: "Compare views" });
  fireEvent.click(within(views).getByRole("tab", { name: "Items" }));
  return client;
}

function ringRow(): HTMLElement {
  const table = screen.getByRole("table", { name: "Equipment" });
  const header = within(table).getByRole("rowheader", { name: "Ring 1:" });
  const row = header.closest("tr");
  if (row === null) {
    throw new Error("no Ring 1 row");
  }
  return row;
}

/** The first jewel socket label of the table of jewels. */
function firstSocketLabel(jewels: HTMLElement): HTMLElement {
  const [label] = within(jewels).getAllByRole("button", { name: /:$/u });
  if (label === undefined) {
    throw new Error("no socket label");
  }
  return label;
}

/** The expanded item that holds `part`. */
function expandedItemOf(part: HTMLElement): HTMLElement {
  const item = part.closest<HTMLElement>(".compare-item-expanded");
  if (item === null) {
    throw new Error("no expanded item");
  }
  return item;
}

describe("items view of the compare tab", () => {
  it("shows the item of each build in each slot with the mark between them", async () => {
    await openItems();
    const row = ringRow();
    expect(within(row).getByRole("button", { name: "Doom Bite — Steel Ring" })).toBeInstanceOf(
      HTMLButtonElement,
    );
    expect(within(row).getByRole("button", { name: "Gale Loop — Steel Ring" })).toBeInstanceOf(
      HTMLButtonElement,
    );
    expect(within(row).getByText("(different)")).toBeInstanceOf(HTMLElement);
    const helmet = within(screen.getByRole("table", { name: "Equipment" })).getByRole("rowheader", {
      name: "Helmet:",
    });
    expect(helmet.closest("tr")?.textContent).toContain("(both empty)");
  });

  it("selects the item set and the tree set of each build", async () => {
    await openItems();
    expect(screen.getByLabelText("Primary item set")).toBeInstanceOf(HTMLSelectElement);
    expect(screen.getByLabelText("Compared build item set")).toBeInstanceOf(HTMLSelectElement);
    expect(screen.getByLabelText("Primary tree set")).toBeInstanceOf(HTMLSelectElement);
    expect(screen.getByLabelText("Compared build tree set")).toBeInstanceOf(HTMLSelectElement);
  });

  it("copies a compared item, and equips it with Equip", async () => {
    const client = await openItems();
    const before = await itemCount(client);
    fireEvent.click(within(ringRow()).getByRole("button", { name: /^Copy Gale Loop/u }));
    await vi.waitFor(async () => {
      await expect(itemCount(client)).resolves.toBe(before + ONE_COPY);
    });
    await expect(ringTitle(client)).resolves.toBe("Doom Bite — Steel Ring");
    fireEvent.click(within(ringRow()).getByRole("button", { name: /^Equip Gale Loop/u }));
    await vi.waitFor(async () => {
      await expect(ringTitle(client)).resolves.toBe("Gale Loop — Steel Ring");
    });
    await expect(itemCount(client)).resolves.toBe(before + TWO_COPIES);
  });

  it("shows the modifiers in expanded mode with the marks of upstream", async () => {
    await openItems();
    fireEvent.click(screen.getByRole("checkbox", { name: "Expanded mode" }));
    const ring = screen.getByRole("region", { name: "Ring 1" });
    const own = within(ring).getByRole("group", { name: "Modifiers of Doom Bite — Steel Ring" });
    const other = within(ring).getByRole("group", { name: "Modifiers of Gale Loop — Steel Ring" });
    // "Copy" and "Equip" sit over the compared item, not in the slot heading.
    const heading = within(ring).getByRole("heading", { level: 4 });
    expect(within(heading).queryByRole("button")).toBeNull();
    expect(
      within(expandedItemOf(other))
        .getAllByRole("button")
        .map((button) => button.textContent),
    ).toStrictEqual(["Copy", "Equip"]);
    expect(
      within(own)
        .getAllByRole("listitem")
        .map((line) => line.textContent),
    ).toStrictEqual(["< +10 to Strength"]);
    expect(
      within(other)
        .getAllByRole("listitem")
        .map((line) => line.textContent),
    ).toStrictEqual(["> +20 to Strength", "+ +5 to Dexterity"]);
  });

  it("shows the stat changes of Equip on hover", async () => {
    const client = await openItems();
    const preview = vi.spyOn(client, "previewComparedItem").mockResolvedValue({
      deltas: [
        { after: 30, before: 20, delta: 10, improved: true, line: "+10 Strength", stat: "Str" },
      ],
      slot: "Ring 1",
    });
    const equip = within(ringRow()).getByRole("button", { name: /^Equip Gale Loop/u });
    fireEvent.mouseEnter(equip);
    const tooltip = await screen.findByRole("complementary", { name: "Equip preview" });
    expect(tooltip.textContent).toContain("Equipping this item in Ring 1 will give you:");
    expect(tooltip.textContent).toContain("(replacing Doom Bite — Steel Ring)");
    await within(tooltip).findByText("+10 Strength");
    expect(preview).toHaveBeenCalledWith(0, { slot: "Ring 1" });
    fireEvent.mouseLeave(equip);
    expect(screen.queryByRole("complementary", { name: "Equip preview" })).toBeNull();
  });

  it("shows the tree around a jewel socket on hover of its label", async () => {
    const client = await renderLoadedPoe1();
    await client.allocatePassiveNodes([8], 0);
    const added = await client.addItem(JEWEL);
    const jewelId = Math.max(...added.jewel_items.map((item) => item.id));
    await compareWithChanged(client, async (changed) => changed.setTreeJewel(8, jewelId));
    const views = screen.getByRole("tablist", { name: "Compare views" });
    fireEvent.click(within(views).getByRole("tab", { name: "Items" }));
    const jewels = await screen.findByRole("table", { name: "Jewels" });
    const label = firstSocketLabel(jewels);
    fireEvent.mouseEnter(label);
    const preview = await screen.findByRole("complementary", { name: "Socket preview" });
    expect(
      within(preview).getByRole("img", { name: "Passive tree around the socket" }),
    ).toBeInstanceOf(HTMLCanvasElement);
    fireEvent.mouseLeave(label);
    expect(screen.queryByRole("complementary", { name: "Socket preview" })).toBeNull();
  });

  it("shows the card of an item on hover", async () => {
    await openItems();
    fireEvent.mouseEnter(within(ringRow()).getByRole("button", { name: "Gale Loop — Steel Ring" }));
    const preview = await screen.findByRole("complementary", { name: "Item preview" });
    expect(preview.textContent).toContain("Gale Loop");
    fireEvent.mouseLeave(within(ringRow()).getByRole("button", { name: "Gale Loop — Steel Ring" }));
    expect(screen.queryByRole("complementary", { name: "Item preview" })).toBeNull();
  });

  it("lists Weapon 1 Set 3 and Weapon 2 Set 3 rows for PoE 2 when either build has 3 weapon sets", async () => {
    const { parseBuildView } = await import("../../../backend/validate/build-view");
    const { VALID_BUILD_VIEW } = await import("../../../testing/fixtures/build-view");
    const base = parseBuildView(
      {
        ...VALID_BUILD_VIEW,
        equipment_slots: ["Weapon 1", "Weapon 2", "Weapon 1 Swap", "Weapon 2 Swap", "Helmet"],
        game: "poe2",
        weapon_set: 1,
        weapon_set_count: 2,
      },
      "get_build_view",
    );
    expect(equipmentRows(base, base).map((row) => row.label)).not.toContain("Weapon 1 Set 3");
    const withSet3 = {
      ...base,
      equipment_slots: [...base.equipment_slots, "Weapon 1 Set 3", "Weapon 2 Set 3"],
      weapon_set_count: 3,
    };
    const labels = equipmentRows(base, withSet3).map((row) => row.label);
    expect(labels.slice(0, 6)).toStrictEqual([
      "Weapon 1",
      "Weapon 2",
      "Weapon 1 Swap",
      "Weapon 2 Swap",
      "Weapon 1 Set 3",
      "Weapon 2 Set 3",
    ]);
  });

  it("shows Prospero's Coins after Ring 3 in PoE 2 only when either build has them", () => {
    const primary = demoBuild("poe2", true);
    const plain = equipmentRows(primary, demoBuild("poe2", true)).map((row) => row.label);
    expect(plain).not.toContain("Prospero's Coin 1");
    expect(plain).not.toContain("Prospero's Coin 2");
    const withCoins = {
      ...demoBuild("poe2", true),
      equipment_slots: [
        ...primary.equipment_slots,
        "Ring 3",
        "Prospero's Coin 1",
        "Prospero's Coin 2",
      ],
    };
    const labels = equipmentRows(primary, withCoins).map((row) => row.label);
    const ring3Index = labels.indexOf("Ring 3");
    expect(labels.slice(ring3Index, ring3Index + 4)).toStrictEqual([
      "Ring 3",
      "Prospero's Coin 1",
      "Prospero's Coin 2",
      "Belt",
    ]);
  });
});
