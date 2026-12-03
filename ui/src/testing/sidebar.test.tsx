// Non-finite stats arrive as `null` over IPC.
/* oxlint-disable unicorn/no-null */

import { POE1_XML, POE2_XML, capState, evaluatedBuild, statValues } from "./test-support";
import { describe, expect, it } from "vitest";
import { render, screen, within } from "@testing-library/react";
import type { BuildView } from "../backend/types";
import { Sidebar } from "../sidebar/Sidebar";
import { createElement } from "react";
import { snapshotStats } from "../state/use-baseline-comparison";

function renderSidebar(build: BuildView): HTMLElement {
  render(createElement(Sidebar, { build, game: build.game }));
  return screen.getByRole("complementary", { name: "Build stats" });
}

describe("sidebar sections", () => {
  it("groups PoE 1 stats into PoB sections", async () => {
    const sidebar = renderSidebar(await evaluatedBuild(POE1_XML));
    const titles = within(sidebar)
      .getAllByRole("region")
      .map((section) => section.getAttribute("aria-label"));
    const values = statValues(sidebar);

    expect(titles).toStrictEqual([
      "Offence",
      "Attributes",
      "Defence & Pools",
      "Resistances",
      "Survivability",
    ]);
    expect(values).toMatchObject({
      "Ignite DPS": "3,200.0",
      Life: "4,210 (3,800 unreserved)",
      Mana: "780 (480 unreserved)",
      "Max Hit": "9,800 / 14,000 / 14,000 / 14,000 / 8,500",
      "Spell Block Chance": "20%",
    });
    expect(values).not.toHaveProperty("Bleed DPS");
    expect(values).not.toHaveProperty("Spirit");
  });

  it("shows Spirit and Deflection for PoE 2 only", async () => {
    const values = statValues(renderSidebar(await evaluatedBuild(POE2_XML)));

    expect(values).toMatchObject({ "Deflect Chance": "12%", Spirit: "100 (40 unreserved)" });
    expect(values).not.toHaveProperty("Spell Block Chance");
    expect(values).not.toHaveProperty("Ignite DPS");
  });

  it("formats resistance overcap and marks capped resistances", async () => {
    const sidebar = renderSidebar(await evaluatedBuild(POE1_XML));

    expect(statValues(sidebar)).toMatchObject({
      "Chaos Resistance": "-30%",
      "Cold Resistance": "75%",
      "Fire Resistance": "75% (+12%)",
    });
    expect(capState(sidebar, "Fire Resistance")).toBe("capped");
    expect(capState(sidebar, "Chaos Resistance")).toBe("uncapped");
  });

  it("hides Total EHP when it is not finite", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const values = statValues(
      renderSidebar({ ...build, stats: { ...build.stats, TotalEHP: null } }),
    );

    expect(values).not.toHaveProperty("Total EHP");
    expect(values).toHaveProperty("Max Hit");
  });
});

describe("sidebar non-finite stats", () => {
  it("keeps a stat that went from 50,000 to infinite, with its transition badge", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const pinned = snapshotStats({ ...build, non_finite_stats: {}, stats: { TotalEHP: 50_000 } });
    const { TotalEHP: _finite, ...rest } = build.stats;
    const infinite: BuildView = { ...build, non_finite_stats: { TotalEHP: "inf" }, stats: rest };
    render(createElement(Sidebar, { baseline: pinned, build: infinite, game: build.game }));
    const sidebar = screen.getByRole("complementary", { name: "Build stats" });

    expect(statValues(sidebar)["Total EHP"]).toBe("∞50,000 → ∞");
  });

  it("shows the kind of each non-finite stat", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const { TotalEHP: _a, Life: _b, Mana: _c, ...rest } = build.stats;
    const mixed: BuildView = {
      ...build,
      non_finite_stats: { Life: "-inf", Mana: "nan", TotalEHP: "inf" },
      stats: rest,
    };
    const values = statValues(renderSidebar(mixed));

    expect(values["Total EHP"]).toBe("∞");
    expect(values["Life"]).toMatch(/^-∞/u);
    expect(values["Mana"]).toMatch(/^NaN/u);
  });
});
