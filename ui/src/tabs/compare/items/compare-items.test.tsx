// Test bodies read as one sequence of user steps.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { currentBuild, renderLoadedPoe1 } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../../backend/types";
import { compareWithChanged } from "../test-helpers";

const LOOP = "Rarity: RARE\nGale Loop\nSteel Ring\n+20 to Strength\n+5 to Dexterity";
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
  await compareWithChanged(client, async (changed) => changed.updateItemText("Ring 1", LOOP));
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
    const own = within(ring).getByRole("list", { name: "Modifiers of Doom Bite — Steel Ring" });
    const other = within(ring).getByRole("list", { name: "Modifiers of Gale Loop — Steel Ring" });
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

  it("shows the card of an item on hover", async () => {
    await openItems();
    fireEvent.mouseEnter(within(ringRow()).getByRole("button", { name: "Gale Loop — Steel Ring" }));
    const preview = await screen.findByRole("complementary", { name: "Item preview" });
    expect(preview.textContent).toContain("Gale Loop");
    fireEvent.mouseLeave(within(ringRow()).getByRole("button", { name: "Gale Loop — Steel Ring" }));
    expect(screen.queryByRole("complementary", { name: "Item preview" })).toBeNull();
  });
});
