// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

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

    // Double-click opens the shared item in the display/editor panel.
    fireEvent.doubleClick(sharedBtn);
    await vi.waitFor(() => {
      expect(screen.getByLabelText<HTMLTextAreaElement>("Custom item text").value).toContain(
        "Doom Bite",
      );
    });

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
    expect(deleteBtn.disabled).toBe(false);
    fireEvent.click(deleteBtn);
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
