// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

import {
  POE1_XML,
  currentBuild,
  importBuild,
  openTab,
  renderApp,
} from "../../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";

const RING = "Rarity: RARE\nDoom Bite\nSteel Ring\n+10 to Strength";
const TITLE = "Doom Bite — Steel Ring";

function sharedSection(): HTMLElement {
  return screen.getByRole("region", { name: "Shared items" });
}

describe("shared items", () => {
  it("go from one build into another build and can be removed", async () => {
    const client = await renderApp();
    openTab("Items");
    fireEvent.change(screen.getByLabelText("Pool item text"), { target: { value: RING } });
    fireEvent.click(screen.getByRole("button", { name: "Add to pool" }));
    fireEvent.click(await screen.findByRole("button", { name: `Share ${TITLE} with all builds` }));
    await within(sharedSection()).findByText(TITLE);

    fireEvent.click(screen.getByRole("button", { name: "New Build" }));
    fireEvent.click(await screen.findByRole("button", { name: "Don't Save" }));
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.all_items).toHaveLength(0);
    });
    fireEvent.click(
      await within(sharedSection()).findByRole("button", { name: `Add ${TITLE} to the build` }),
    );
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.all_items.map(({ raw }) => raw)).toStrictEqual([RING]);
    });

    const remove = `Remove ${TITLE} from the shared items`;
    fireEvent.click(within(sharedSection()).getByRole("button", { name: remove }));
    fireEvent.click(within(sharedSection()).getByRole("button", { name: "Confirm remove" }));
    await vi.waitFor(() => {
      expect(within(sharedSection()).queryByText(TITLE)).toBeNull();
    });
    const kept = await currentBuild(client);
    expect(kept.all_items).toHaveLength(1);
  });

  it("show the error of a failed read", async () => {
    const client = await renderApp();
    vi.spyOn(client, "listSharedItems").mockRejectedValue(new Error("damaged file"));
    await importBuild(POE1_XML);
    openTab("Items");
    const alert = await within(sharedSection()).findByRole("alert");
    expect(alert.textContent).toBe("damaged file");
  });
});
