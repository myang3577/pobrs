import {
  POE2_XML,
  chooseListEntry,
  importBuild,
  loadData,
  openConfigTab,
  openTab,
  renderApp,
  renderLoadedPoe1,
} from "../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { App } from "../../App";
import { createMockClient } from "../../backend/mock-backend";

function previewPanel(): HTMLElement {
  return screen.getByRole("region", { name: "Preview" });
}

function openPreviewPanel(): HTMLElement {
  openTab("Preview");
  return previewPanel();
}

async function openLoadedPoe2Preview(): Promise<HTMLElement> {
  await renderApp();
  fireEvent.click(screen.getByRole("button", { name: "PoE 2" }));
  await loadData("PoE 2");
  await importBuild(POE2_XML);
  openTab("Preview");
  return previewPanel();
}

describe("preview tab", () => {
  it("shows the empty state when no build is open", async () => {
    const client = createMockClient();
    vi.spyOn(client, "getBuildView").mockImplementation(async () => {
      await Promise.resolve();
    });
    render(<App client={client} />);
    await screen.findByText("Game data: Not Loaded");
    openTab("Preview");
    expect(within(previewPanel()).getByText("Import a build to preview it.")).toBeInstanceOf(
      HTMLElement,
    );
  });

  it("shows a hint when game data is not loaded yet and hides empty tree and notes", async () => {
    await renderApp();
    openTab("Preview");
    const panel = previewPanel();
    expect(within(panel).getByRole("heading", { level: 1 }).textContent).toBe("Level 1 Marauder");
    expect(within(panel).getByText("Load game data to calculate build stats.")).toBeInstanceOf(
      HTMLElement,
    );
    expect(within(panel).queryByRole("region", { name: "Passive Tree" })).toBeNull();
    expect(within(panel).queryByRole("region", { name: "Notes" })).toBeNull();
  });

  it("renders the PoE 1 header and thresholded core, defence, and offence stats", async () => {
    await renderLoadedPoe1();
    openTab("Preview");
    const panel = previewPanel();
    expect(within(panel).getByRole("heading", { level: 1 }).textContent).toBe(
      "Level 90 Juggernaut Cleave",
    );
    expect(within(panel).getByRole("region", { name: "Core" }).textContent).toContain("4,210");
    const defence = within(panel).getByRole("region", { name: "Defence" });
    expect(within(defence).getByTitle("Fire Resistance").dataset["tone"]).toBe("fire");
    expect(within(defence).queryByText("Evasion")).toBeNull();
    expect(within(panel).getByRole("region", { name: "Offence" }).textContent).toContain(
      "125,430.5",
    );
  });

  it("shows PoE 1 bandit and pantheon choices when set", async () => {
    await renderLoadedPoe1();
    await openConfigTab();
    chooseListEntry("Bandit quest:", "Help Oak");
    chooseListEntry("Major God:", "Soul of Lunaris");
    await vi.waitFor(() => {
      expect(screen.getByRole("combobox", { name: "Bandit quest:" }).textContent).toBe("Help Oak");
      expect(screen.getByRole("combobox", { name: "Major God:" }).textContent).toBe(
        "Soul of Lunaris",
      );
    });

    openTab("Preview");
    const choices = within(previewPanel()).getByRole("region", { name: "Choices" });
    expect(choices.textContent).toContain("Help Oak");
    expect(choices.textContent).toContain("Soul of Lunaris");
  });

  it("renders PoE 2 Spirit and omits PoE 1 choices", async () => {
    const panel = await openLoadedPoe2Preview();
    expect(within(panel).getByRole("heading", { level: 1 }).textContent).toMatch(
      /^Level 90 Stormweaver/u,
    );
    expect(within(panel).getByText("PoE 2")).toBeInstanceOf(HTMLElement);
    expect(within(panel).getByText("1.0")).toBeInstanceOf(HTMLElement);
    expect(within(panel).getByRole("region", { name: "Core" }).textContent).toContain("Spirit100");
    expect(within(panel).queryByRole("region", { name: "Choices" })).toBeNull();
  });

  it("renders Gear with rarity colors and hover item card", async () => {
    await renderLoadedPoe1();
    const gear = within(openPreviewPanel()).getByRole("region", { name: "Gear" });
    const ringButton = within(gear).getByRole("button", { name: "Doom Bite, Steel Ring" });

    expect(ringButton.className).toContain("item-card-rare");
    fireEvent.mouseEnter(ringButton);
    expect(within(gear).getByRole("tooltip").textContent).toContain("+10 to Strength");
    fireEvent.mouseLeave(ringButton);
    expect(within(gear).queryByRole("tooltip")).toBeNull();
  });

  it("renders Gems with main group marker and dimmed disabled supports", async () => {
    await renderLoadedPoe1();
    const gems = within(openPreviewPanel()).getByRole("region", { name: "Gems" });
    const mainGroup = within(gems).getByRole("article", { name: "Main" });
    const [, supportRow] = within(mainGroup).getAllByRole("listitem");

    expect(mainGroup.dataset["main"]).toBe("true");
    expect(
      within(mainGroup)
        .getAllByRole("listitem")
        .map((row) => row.textContent),
    ).toStrictEqual(["Cleave20/20", "Melee Physical Damage20/0"]);
    expect(supportRow?.dataset["disabled"]).toBe("true");
  });

  it("renders Passive Tree with allocated notables and read-only Notes", async () => {
    await renderLoadedPoe1();
    const panel = openPreviewPanel();
    const treeSection = within(panel).getByRole("region", { name: "Passive Tree" });

    expect(within(treeSection).getByLabelText("Passive tree").tagName).toBe("CANVAS");
    expect(
      within(within(treeSection).getByRole("list", { name: "Notables" }))
        .getAllByRole("listitem")
        .map((item) => item.textContent),
    ).toStrictEqual(["notable 4"]);

    const notesSection = within(panel).getByRole("region", { name: "Notes" });
    expect(notesSection.textContent).toContain("Demo build notes.");
    expect(notesSection.textContent).toContain("Passive points: 120");
  });
});
