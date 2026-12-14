// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, vitest/max-expects */

import {
  POE1_XML,
  currentBuild,
  importBuild,
  openTab,
  renderApp,
} from "../../../../testing/test-support";
import { closestListItem, dragElement } from "../list/pool-list-fixture";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { displayItemPanel } from "../../../../testing/fixtures/items-ui";

const TITLE = "Doom Bite — Steel Ring";

function sharedSection(): HTMLElement {
  return screen.getByRole("region", { name: "Shared items" });
}

function poolSection(): HTMLElement {
  return screen.getByRole("region", { name: "Item and jewel pool" });
}

describe("shared items", () => {
  it("shares by drag, adds to another build by drag, opens on double-click, and deletes via confirm modal", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    openTab("Items");

    expect(within(sharedSection()).getByText("Shared items:")).toBeDefined();
    const deleteBtn = within(sharedSection()).getByRole<HTMLButtonElement>("button", {
      name: "Delete",
    });
    expect(deleteBtn.disabled).toBe(true);

    const poolLi = closestListItem(within(poolSection()).getByRole("button", { name: TITLE }));
    dragElement(poolLi, sharedSection());
    const sharedBtn = await within(sharedSection()).findByRole("button", { name: TITLE });

    // Double-click shows the shared item as the display item, which hides the shared items.
    fireEvent.doubleClick(sharedBtn);
    const panel = displayItemPanel();
    await within(panel).findByRole("button", { name: "Add to build" });
    expect(within(panel).getByLabelText("Item card").textContent).toContain("Doom Bite");
    expect(screen.queryByRole("region", { name: "Shared items" })).toBeNull();
    fireEvent.click(within(panel).getByRole("button", { name: "Cancel" }));
    await within(displayItemPanel()).findByRole("button", { name: "Craft item..." });

    // Switch to a clean build and drag the shared item into its item list.
    await client.newBuild("poe1");
    await vi.waitFor(() => {
      expect(within(sharedSection()).getByRole("button", { name: TITLE })).toBeDefined();
    });
    const sharedLi = closestListItem(within(sharedSection()).getByRole("button", { name: TITLE }));
    dragElement(sharedLi, poolSection());
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.all_items.some((entry) => entry.title === TITLE)).toBe(true);
    });

    // Select and delete via the single top-right Delete button + confirm modal.
    fireEvent.click(within(sharedSection()).getByRole("button", { name: TITLE }));
    const shownDelete = within(sharedSection()).getByRole<HTMLButtonElement>("button", {
      name: "Delete",
    });
    expect(shownDelete.disabled).toBe(false);
    fireEvent.click(shownDelete);
    const dialog = screen.getByRole("dialog", { name: "Delete Item" });
    expect(dialog.textContent).toContain(
      `Are you sure you want to remove '${TITLE}' from the shared item list?`,
    );
    fireEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
    await vi.waitFor(() => {
      expect(within(sharedSection()).queryByRole("button", { name: TITLE })).toBeNull();
    });
  });

  it("shows the error of a failed read", async () => {
    const client = await renderApp();
    vi.spyOn(client, "listSharedItems").mockRejectedValue(new Error("damaged file"));
    await importBuild(POE1_XML);
    openTab("Items");
    const alert = await within(sharedSection()).findByRole("alert");
    expect(alert.textContent).toBe("damaged file");
  });
});
