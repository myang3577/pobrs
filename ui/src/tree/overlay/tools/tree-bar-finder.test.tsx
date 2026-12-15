// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import { currentBuild, openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";

const DIALOG = "Find a Timeless Jewel";

function change(label: string, value: string): void {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}

describe("find Timeless Jewel of the tree bar", () => {
  it("stays open after it adds a jewel to the build, as upstream", async () => {
    const client = await renderLoadedPoe1();
    openTab("Tree");
    fireEvent.click(await screen.findByRole("button", { name: "Find Timeless Jewel" }));
    const dialog = await screen.findByRole("dialog", { name: DIALOG });
    await within(dialog).findByRole("option", { name: "Lethal Pride" });
    change("Jewel Type:", "2");
    await within(dialog).findByRole("option", { name: "Double Damage" });
    change("Search for Node:", "karui_notable_double_damage");
    fireEvent.click(within(dialog).getByRole("button", { name: "Search" }));
    const top = await within(dialog).findByRole("option", { name: /^10500:/u });
    const before = await currentBuild(client);
    const itemsBefore = before.jewel_items.length;
    fireEvent.doubleClick(top);

    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.jewel_items.length).toBeGreaterThan(itemsBefore);
    });
    await vi.waitFor(() => {
      expect(top.className).toBe("muted");
    });
    expect(screen.getByRole("dialog", { name: DIALOG })).toBe(dialog);
  });
});
