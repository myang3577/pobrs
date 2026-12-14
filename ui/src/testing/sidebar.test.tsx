import {
  POE1_XML,
  POE2_XML,
  evaluatedBuild,
  openTab,
  renderLoadedPoe1,
  statValues,
} from "./test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { BuildView } from "../backend/types";
import { Sidebar } from "../sidebar/Sidebar";
import { createElement } from "react";

async function noBreakdown(): Promise<undefined> {
  await Promise.resolve();
}

function renderSidebar(build: BuildView): HTMLElement {
  render(
    createElement(Sidebar, {
      build,
      buildRevision: 1,
      game: build.game,
      getSidebarBreakdown: noBreakdown,
    }),
  );
  return screen.getByRole("complementary", { name: "Build stats" });
}

function sidebarRegion(): HTMLElement {
  return screen.getByRole("complementary", { name: "Build stats" });
}

describe("sidebar stat list", () => {
  it("shows PoE 1 stats in blocks without titles", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const sidebar = renderSidebar(build);
    const values = statValues(sidebar);

    expect(sidebar.querySelectorAll("dl")).toHaveLength(build.sidebar.player.length);
    expect(sidebar.querySelector("h3")).toBeNull();
    expect(values).toMatchObject({
      "Chaos Max Hit": "8,500",
      "Cold Max Hit": "14,000",
      "Fire Max Hit": "14,000",
      "Ignite DPS": "3,200",
      "Lightning Max Hit": "14,000",
      "Phys Max Hit": "9,800",
      "Spell Block Chance": "20%",
      "Total Life": "4,210",
      "Total Mana": "780",
      "Unreserved Life": "3,800",
      "Unreserved Mana": "480",
    });
    expect(values).not.toHaveProperty("Bleed DPS");
    expect(values).not.toHaveProperty("Total Spirit");
  });

  it("shows Spirit and Deflection for PoE 2 only", async () => {
    const values = statValues(renderSidebar(await evaluatedBuild(POE2_XML)));

    expect(values).toMatchObject({ "Deflect Chance": "12%", "Total Spirit": "100" });
    expect(values).not.toHaveProperty("Spell Block Chance");
    expect(values).not.toHaveProperty("Ignite DPS");
  });

  it("shows the overcap of a resistance", async () => {
    const sidebar = renderSidebar(await evaluatedBuild(POE1_XML));

    expect(statValues(sidebar)).toMatchObject({
      "Chaos Resistance": "-30%",
      "Cold Resistance": "75%",
      "Fire Resistance": "75% (+12%)",
    });
  });
});

describe("sidebar stat breakdown", () => {
  it("pins the breakdown of a stat beside the sidebar and stays on the tab", async () => {
    const client = await renderLoadedPoe1();
    openTab("Tree");
    const spy = vi.spyOn(client, "getSidebarBreakdown");
    fireEvent.click(within(sidebarRegion()).getByRole("button", { name: "4,210" }));

    const breakdown = await screen.findByRole("region", { name: "Total breakdown" });
    expect(breakdown.dataset["pinned"]).toBe("true");
    expect(spy).toHaveBeenCalledWith("Life");
    expect(screen.getByRole("tab", { selected: true }).textContent).toBe("Tree");
  });
});
