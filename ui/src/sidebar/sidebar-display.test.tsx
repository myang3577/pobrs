// The IPC types have null for an absent value.
/* oxlint-disable unicorn/no-null */

// Counts and stat values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { SidebarRow, SidebarView } from "../backend/types/calcs";
import { describe, expect, it } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { BuildView } from "../backend/types";
import { Sidebar } from "./Sidebar";
import { SidebarWarnings } from "./SidebarWarnings";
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

const NO_SIDEBAR: SidebarView = { minion: null, player: [], skill_disabled: false, warnings: [] };

async function noBreakdown(): Promise<undefined> {
  await Promise.resolve();
}

function renderSidebar(sidebar: Partial<SidebarView>, build: Partial<BuildView> = {}): HTMLElement {
  const view = { ...demoBuild("poe1", true), ...build, sidebar: { ...NO_SIDEBAR, ...sidebar } };
  render(
    createElement(Sidebar, {
      build: view,
      buildRevision: 1,
      game: "poe1",
      getSidebarBreakdown: noBreakdown,
    }),
  );
  return screen.getByRole("complementary", { name: "Build stats" });
}

function renderWarnings(warnings: readonly string[]): HTMLElement {
  return render(createElement(SidebarWarnings, { warnings })).container;
}

function row(sidebar: HTMLElement, key: string): HTMLElement {
  const found = sidebar.querySelector<HTMLElement>(`.stat-row[data-stat="${key}"]`);
  if (found === null) {
    throw new Error(`no row ${key}`);
  }
  return found;
}

/** The text of the headers and the rows of the sidebar, in order. */
function lines(sidebar: HTMLElement): readonly string[] {
  return [...sidebar.querySelectorAll("h3, .skill-disabled, dt")].map(
    (line) => line.textContent ?? "",
  );
}

describe("sidebar rows", () => {
  it("shows the label with a colon, value, note, color, and sign of each row in blocks", () => {
    const sidebar = renderSidebar({
      player: [
        [{ ...BASE_ROW, color: "LIFE" }],
        [{ ...BASE_ROW, key: "FireResist", negative: true, note: "+12%", text: "-20%" }],
      ],
    });
    // Upstream separates the blocks with gaps, without titles.
    expect(sidebar.querySelectorAll("dl")).toHaveLength(2);
    expect(sidebar.querySelectorAll("h3")).toHaveLength(0);
    expect(row(sidebar, "Life").querySelector("dt")?.textContent).toBe("Total Life:");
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
    const sidebar = renderSidebar({ player: [[skill, BASE_ROW]] });
    const part = row(sidebar, "SkillDPS:0").querySelector(".stat-skill-part");
    expect(part?.textContent).toBe("Combined Average Projectiles");
    expect(row(sidebar, "Life").querySelector(".stat-skill-part")).toBeNull();
  });

  it("shows the skill of a best effect on a line under the row, as upstream does", () => {
    const ignite = { ...BASE_ROW, key: "SkillDPS:1", label: "Best Ignite DPS", source: "Arc" };
    const sidebar = renderSidebar({ player: [[ignite]] });
    const values = [...row(sidebar, "SkillDPS:1").querySelectorAll("dd")].map((line) => [
      line.className,
      line.textContent,
    ]);
    expect(values).toStrictEqual([
      ["", "4,321"],
      ["stat-skill-source", "from Arc"],
    ]);
  });

  it("puts the minion under Minion: and the player under Player:, as upstream", () => {
    const minion = [[{ ...BASE_ROW, key: "Minion.Life" }]];
    const sidebar = renderSidebar({ minion, player: [[BASE_ROW]], skill_disabled: true });
    expect(lines(sidebar)).toStrictEqual([
      "Minion:",
      "Total Life:",
      "Player:",
      "Skill disabled:",
      "Total Life:",
    ]);
  });

  it("has no Player: header and puts Skill disabled: first without a minion", () => {
    const sidebar = renderSidebar({ player: [[BASE_ROW]], skill_disabled: true });
    expect(lines(sidebar)).toStrictEqual(["Skill disabled:", "Total Life:"]);
  });
});

describe("sidebar warnings", () => {
  it("shows the count, and the warnings on hover", () => {
    renderWarnings(["Your unreserved Mana is negative", "Low accuracy"]);
    const count = screen.getByRole("button", { name: "2 Warnings" });
    expect(screen.queryByRole("tooltip")).toBeNull();
    fireEvent.mouseEnter(count);
    const tooltip = screen.getByRole("tooltip", { name: "Build warnings" });
    expect(within(tooltip).getAllByRole("listitem")).toHaveLength(2);
    fireEvent.mouseLeave(count);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("shows nothing without warnings", () => {
    expect(renderWarnings([]).childElementCount).toBe(0);
  });
});
