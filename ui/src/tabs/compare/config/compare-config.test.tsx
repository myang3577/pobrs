// Test bodies read as one sequence of user steps.

import { currentBuild, renderLoadedPoe1 } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { openComparedView } from "../test-helpers";

const POWER = "Do you use Power Charges?";
const FRENZY = "Do you use Frenzy Charges?";

async function openConfigView(): Promise<void> {
  await openComparedView("Config");
  fireEvent.click(await screen.findByRole("button", { name: "Show All Configurations" }));
}

function row(name: string): HTMLElement {
  return screen.getByRole("group", { name });
}

function bandit(side: string): HTMLElement {
  return within(row("Bandit quest:")).getByRole("combobox", { name: side });
}

function toggle(name: string, side: string): void {
  fireEvent.click(within(row(name)).getByLabelText(side));
}

/** The names of `element` and the elements next to it, in order. */
function siblingNames(element: HTMLElement): readonly (string | null)[] {
  const children = [...(element.parentElement?.children ?? [])];
  return children.map((child) => child.getAttribute("aria-label") ?? child.textContent);
}

describe("config comparison", () => {
  it("edits each build and marks the options that differ", async () => {
    await renderLoadedPoe1();
    await openConfigView();
    expect(row(POWER).dataset["differs"]).toBe("false");

    toggle(POWER, "Compared build");
    await vi.waitFor(() => {
      expect(row(POWER).dataset["differs"]).toBe("true");
    });
    expect(screen.getByText(/Combat\s+\(1 diff\)/u)).toBeInstanceOf(HTMLElement);

    // The demo builds use power charges, so both toggles turn them off.
    toggle(POWER, "Your build");
    await vi.waitFor(() => {
      expect(row(POWER).dataset["differs"]).toBe("false");
    });
    expect(within(row(POWER)).getByLabelText<HTMLInputElement>("Your build").checked).toBe(false);
  });

  it("copies the config of the compared build to the active build", async () => {
    const client = await renderLoadedPoe1();
    await openConfigView();
    toggle(FRENZY, "Compared build");
    await vi.waitFor(() => {
      expect(row(FRENZY).dataset["differs"]).toBe("true");
    });
    fireEvent.click(screen.getByRole("button", { name: "Copy Config from Compare Build" }));
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.config).toContainEqual({
        kind: "bool",
        name: "useFrenzyCharges",
        value: "true",
      });
    });
    await vi.waitFor(() => {
      expect(row(FRENZY).dataset["differs"]).toBe("false");
    });
  });

  it("changes the bandit of the compared build only", async () => {
    const client = await renderLoadedPoe1();
    await openConfigView();
    fireEvent.click(bandit("Compared build"));
    fireEvent.click(screen.getByRole("option", { name: "Help Oak" }));
    await vi.waitFor(() => {
      expect(bandit("Compared build").textContent).toBe("Help Oak");
    });
    expect(row("Bandit quest:").dataset["differs"]).toBe("true");
    expect(bandit("Your build").textContent).toBe("Kill all");
    const active = await currentBuild(client);
    expect(active.bandit).toBeNull();
  });

  it("filters the options with the search box", async () => {
    await renderLoadedPoe1();
    await openConfigView();
    fireEvent.change(screen.getByLabelText("Search config options"), {
      target: { value: "frenzy" },
    });
    expect(row(FRENZY)).toBeInstanceOf(HTMLElement);
    expect(screen.queryByRole("group", { name: POWER })).toBeNull();
  });

  it("lays out the header in 2 rows and focuses the search on Ctrl+F", async () => {
    await renderLoadedPoe1();
    await openConfigView();
    const search = screen.getByLabelText("Search config options");
    expect(siblingNames(search)).toStrictEqual([
      "Config set:DefaultSet 2",
      "Copy Config from Compare Build",
      "Search config options",
      "Hide Ineligible Configurations",
    ]);
    fireEvent.keyDown(document, { ctrlKey: true, key: "f" });
    expect(document.activeElement).toBe(search);
  });

  it("shows the sections as boxes that do not collapse", async () => {
    await renderLoadedPoe1();
    await openConfigView();
    const combat = screen.getByRole("region", { name: "When In Combat" });
    expect([combat.tagName, combat.dataset["column"]]).toStrictEqual(["SECTION", "1"]);
    expect(combat.closest("details")).toBeNull();
  });

  it("shows the help of an option on hover of its row", async () => {
    await renderLoadedPoe1();
    await openConfigView();
    const onslaught = row("Do you have Onslaught?");
    fireEvent.mouseEnter(onslaught);
    expect(screen.getByRole("tooltip").textContent).toBe("This will enable the Onslaught buff.");
    fireEvent.mouseLeave(onslaught);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });
});
