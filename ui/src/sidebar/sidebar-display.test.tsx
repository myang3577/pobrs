// The IPC types have null for an absent value.
/* oxlint-disable unicorn/no-null */

// Counts and stat values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { SidebarRow, SidebarView } from "../backend/types/calcs";
import { describe, expect, it } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { BaselineStats } from "../stats/stat-delta";
import type { BuildView } from "../backend/types";
import { Sidebar } from "./Sidebar";
import { createElement } from "react";
import { demoBuild } from "../backend/mock-demo";

const BASE_ROW: SidebarRow = {
  breakdown: null,
  color: null,
  key: "Life",
  label: "Total Life",
  lower_is_better: false,
  negative: false,
  note: null,
  scale: 1,
  skill_part: null,
  source: null,
  text: "4,321",
};

const NO_SIDEBAR: SidebarView = { minion: [], player: [], skill_disabled: false, warnings: [] };

function renderSidebar(
  sidebar: Partial<SidebarView>,
  build: Partial<BuildView> = {},
  baseline?: BaselineStats,
): HTMLElement {
  const view = { ...demoBuild("poe1", true), ...build, sidebar: { ...NO_SIDEBAR, ...sidebar } };
  render(createElement(Sidebar, { baseline, build: view, game: "poe1" }));
  return screen.getByRole("complementary", { name: "Build stats" });
}

function row(sidebar: HTMLElement, key: string): HTMLElement {
  const found = sidebar.querySelector<HTMLElement>(`.stat-row[data-stat="${key}"]`);
  if (found === null) {
    throw new Error(`no row ${key}`);
  }
  return found;
}

describe("sidebar rows", () => {
  it("shows the label, value, note, color, and sign of each row", () => {
    const sidebar = renderSidebar({
      player: [
        {
          blocks: [
            [{ ...BASE_ROW, color: "LIFE" }],
            [{ ...BASE_ROW, key: "FireResist", negative: true, note: "+12%", text: "-20%" }],
          ],
          title: "Pools",
        },
      ],
    });
    const section = within(sidebar).getByRole("region", { name: "Pools" });
    expect(section.querySelectorAll("dl")).toHaveLength(2);
    expect(row(sidebar, "Life").querySelector("dt")?.dataset["tone"]).toBe("life");
    const values = ["Life", "FireResist"].map((key) => row(sidebar, key).querySelector("dd"));
    expect(values.map((value) => [value?.textContent, value?.dataset["negative"]])).toStrictEqual([
      ["4,321", undefined],
      ["-20% (+12%)", "true"],
    ]);
  });

  it("shows the part of a Full DPS skill under its row", () => {
    const skill = {
      ...BASE_ROW,
      key: "SkillDPS:0",
      label: "Galvanic Arrow",
      skill_part: "Combined Average Projectiles",
    };
    const sidebar = renderSidebar({ player: [{ blocks: [[skill, BASE_ROW]], title: "Offence" }] });
    const part = row(sidebar, "SkillDPS:0").querySelector(".stat-skill-part");
    expect(part?.textContent).toBe("Combined Average Projectiles");
    expect(row(sidebar, "Life").querySelector(".stat-skill-part")).toBeNull();
  });

  it("shows the skill of a best effect on a line under the row, as upstream does", () => {
    const ignite = { ...BASE_ROW, key: "SkillDPS:1", label: "Best Ignite DPS", source: "Arc" };
    const sidebar = renderSidebar({ player: [{ blocks: [[ignite]], title: "Offence" }] });
    const lines = [...row(sidebar, "SkillDPS:1").querySelectorAll("dd")].map((line) => [
      line.className,
      line.textContent,
    ]);
    expect(lines).toStrictEqual([
      ["", "4,321"],
      ["stat-skill-source", "from Arc"],
    ]);
  });

  it("puts the sections of a minion before those of the player", () => {
    const section = { blocks: [[BASE_ROW]], title: "Offence" };
    const minion = { ...section, blocks: [[{ ...BASE_ROW, key: "Minion.Life" }]] };
    const sidebar = renderSidebar({ minion: [minion], player: [section] });
    const names = within(sidebar)
      .getAllByRole("region")
      .map((region) => region.getAttribute("aria-label"));
    expect(names.indexOf("Minion Offence")).toBeLessThan(names.indexOf("Offence"));
  });

  it("lists the warnings of the build and a disabled skill", () => {
    const sidebar = renderSidebar({
      player: [{ blocks: [[BASE_ROW]], title: "Pools" }],
      skill_disabled: true,
      warnings: ["Your unreserved Mana is negative", "Bleed DPS exceeds in game limit"],
    });
    const warnings = within(sidebar).getByRole("region", { name: "Build warnings" });
    expect(within(warnings).getByText("2 warnings")).not.toBeNull();
    expect(within(warnings).getAllByRole("listitem")).toHaveLength(2);
    expect(within(sidebar).getByText("Main skill disabled")).not.toBeNull();
  });

  it("collapses a section", () => {
    const sidebar = renderSidebar({ player: [{ blocks: [[BASE_ROW]], title: "Pools" }] });
    const details = within(sidebar).getByRole("region", { name: "Pools" }).querySelector("details");
    expect(details?.open).toBe(true);
    const summary = within(sidebar).getByText("Pools");
    fireEvent.click(summary);
    expect(details?.open).toBe(false);
  });
});

describe("sidebar changes against a baseline", () => {
  const rows: SidebarRow[] = [
    { ...BASE_ROW, key: "ManaCost", lower_is_better: true },
    { ...BASE_ROW, key: "EffectiveMovementSpeedMod", scale: 100 },
  ];

  it("colors a lower cost as better and scales a modifier", () => {
    const sidebar = renderSidebar(
      { player: [{ blocks: [rows], title: "Offence" }] },
      { stats: { EffectiveMovementSpeedMod: 1.3, ManaCost: 10 } },
      { EffectiveMovementSpeedMod: 1.2, ManaCost: 20 },
    );
    const cost = row(sidebar, "ManaCost").querySelector<HTMLElement>(".stat-delta");
    expect(cost?.textContent).toBe("-10 (-50%)");
    expect(cost?.dataset["direction"]).toBe("positive");
    const speed = row(sidebar, "EffectiveMovementSpeedMod").querySelector(".stat-delta");
    expect(speed?.textContent).toBe("+10 (+8.3%)");
  });
});
