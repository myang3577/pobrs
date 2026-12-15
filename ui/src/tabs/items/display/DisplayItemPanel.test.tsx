// Test bodies read as one sequence of user steps; button positions read clearer as literals.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

import {
  addCustomItem,
  createCustomItem,
  displayItemPanel,
  openSlotItem,
} from "../../../testing/fixtures/items-ui";
import { currentBuild, openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { slotItemText } from "../../../testing/fixtures/display-item";

const BELT = "Rarity: RARE\nTitan Cord\nLeather Belt\n+60 to maximum Life";

async function openItemsTab(): Promise<Awaited<ReturnType<typeof renderLoadedPoe1>>> {
  const client = await renderLoadedPoe1();
  openTab("Items");
  return client;
}

describe("display item", () => {
  it("offers Craft item..., Create custom..., the tip, and the shared items with no open item", async () => {
    await openItemsTab();
    const panel = displayItemPanel();
    expect(
      within(panel)
        .getAllByRole("button")
        .map((button) => button.textContent),
    ).toStrictEqual(["Craft item...", "Create custom..."]);
    expect(panel.textContent).toContain("Double-click an item from one of the lists");
    expect(screen.getByRole("region", { name: "Shared items" })).toBeDefined();
  });

  it("adds a created item to the build only with Add to build, into a free slot", async () => {
    const client = await openItemsTab();
    const panel = await createCustomItem(BELT);
    expect(
      within(panel)
        .getAllByRole("button")
        .slice(0, 3)
        .map((button) => button.textContent),
    ).toStrictEqual(["Add to build", "Edit...", "Cancel"]);
    expect(within(panel).getByRole("article", { name: "Item card" }).textContent).toContain(
      "Titan Cord",
    );
    expect(screen.queryByRole("region", { name: "Shared items" })).toBeNull();
    const before = await currentBuild(client);
    expect(before.all_items.some((item) => item.raw === BELT)).toBe(false);

    fireEvent.click(within(panel).getByRole("button", { name: "Add to build" }));
    await within(displayItemPanel()).findByRole("button", { name: "Craft item..." });
    const build = await currentBuild(client);
    expect(build.items.find((item) => item.slot === "Belt")?.raw).toBe(BELT);
  });

  it("edits an equipped item with E, Edit..., and Save, and Cancel drops the edits", async () => {
    const client = await openItemsTab();
    await addCustomItem(BELT);
    let panel = await openSlotItem("Belt");
    fireEvent.click(within(panel).getByRole("button", { name: "Edit..." }));
    const dialog = screen.getByRole("dialog", { name: "Edit Item Text" });
    const text = within(dialog).getByLabelText<HTMLTextAreaElement>("Item text");
    expect(text.value).toBe("Titan Cord\nLeather Belt\n+60 to maximum Life");
    fireEvent.change(text, { target: { value: "Doom Cord\nLeather Belt\n+70 to maximum Life" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await within(panel).findByText("Doom Cord");
    await expect(slotItemText(client, "Belt")).resolves.toBe(BELT);

    fireEvent.click(within(panel).getByRole("button", { name: "Cancel" }));
    await within(displayItemPanel()).findByRole("button", { name: "Craft item..." });
    await expect(slotItemText(client, "Belt")).resolves.toBe(BELT);

    panel = await openSlotItem("Belt");
    fireEvent.click(within(panel).getByRole("button", { name: "Edit..." }));
    const again = screen.getByRole("dialog", { name: "Edit Item Text" });
    fireEvent.change(within(again).getByLabelText("Item text"), {
      target: { value: "Doom Cord\nLeather Belt\n+70 to maximum Life" },
    });
    fireEvent.click(within(again).getByRole("button", { name: "Save" }));
    await within(panel).findByText("Doom Cord");
    fireEvent.click(within(panel).getByRole("button", { name: "Save" }));
    await vi.waitFor(async () => {
      await expect(slotItemText(client, "Belt")).resolves.toBe(
        "Rarity: RARE\nDoom Cord\nLeather Belt\n+70 to maximum Life",
      );
    });
  });

  it("crafts a new item from a base with the Craft Item dialog", async () => {
    await openItemsTab();
    fireEvent.click(within(displayItemPanel()).getByRole("button", { name: "Craft item..." }));
    const dialog = await screen.findByRole("dialog", { name: "Craft Item" });
    await within(dialog).findByRole("option", { name: "Ring" });
    fireEvent.change(within(dialog).getByLabelText("Type:"), { target: { value: "Ring" } });
    fireEvent.change(within(dialog).getByLabelText("Name"), { target: { value: "Doom Bite" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Create" }));
    const panel = displayItemPanel();
    await within(panel).findByRole("button", { name: "Add to build" });
    expect(within(panel).getByRole("article", { name: "Item card" }).textContent).toContain(
      "Doom Bite",
    );
  });
});
