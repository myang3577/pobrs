import { CalcsTabHarness, POE1_XML, evaluatedBuild } from "../../../testing/test-support";
import type { FullDpsSkillRow, StatBreakdown } from "../../../backend/types";
import { describe, expect, it } from "vitest";
import { render, screen, within } from "@testing-library/react";
import { FullDpsSkillsTable } from "./FullDpsSkillsTable";
import { createElement } from "react";

const ROWS: readonly FullDpsSkillRow[] = [
  {
    combined_dps: 30_000,
    count: 1,
    dot_dps: 5000,
    group_index: 0,
    group_label: "Main",
    hit_dps: 25_000,
    share_percent: 75,
    skill_name: "Cleave",
  },
  {
    combined_dps: 10_000,
    count: 2,
    dot_dps: 0,
    group_index: 2,
    group_label: "Totems",
    hit_dps: 10_000,
    share_percent: 25,
    skill_name: "Ancestral Warchief",
  },
];

function cellTexts(table: HTMLElement): string[][] {
  return within(table)
    .getAllByRole("row")
    .map((row) => [...row.querySelectorAll("th, td")].map((cell) => cell.textContent));
}

async function noBreakdown(): Promise<StatBreakdown | undefined> {
  await Promise.resolve();
  return undefined;
}

describe("full DPS skills table", () => {
  it("lists the group, skill, count, DPS parts, and share of each skill", () => {
    render(<FullDpsSkillsTable rows={ROWS} />);

    const table = screen.getByRole("table", { name: "Full DPS Skills" });
    expect(cellTexts(table)).toStrictEqual([
      ["Group", "Skill", "Count", "Hit DPS", "DoT DPS", "Combined DPS", "Share"],
      ["1: Main", "Cleave", "1", "25,000.0", "5,000.0", "30,000.0", "75%"],
      ["3: Totems", "Ancestral Warchief", "2", "10,000.0", "0.0", "10,000.0", "25%"],
    ]);
  });

  it("starts open under a summary that collapses it", () => {
    render(<FullDpsSkillsTable rows={ROWS} />);

    const summary = screen.getByText("Full DPS Skills");
    expect([summary.tagName, summary.closest("details")?.open]).toStrictEqual(["SUMMARY", true]);
  });

  it("appears in the Calcs tab only when skills count toward Full DPS", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const { rerender } = render(
      <CalcsTabHarness build={build} buildRevision={1} getStatBreakdown={noBreakdown} />,
    );
    expect(screen.queryByText("Full DPS Skills")).toBeNull();

    rerender(
      createElement(CalcsTabHarness, {
        build: { ...build, full_dps_skills: ROWS },
        buildRevision: 2,
        getStatBreakdown: noBreakdown,
      }),
    );
    expect(screen.getByRole("table", { name: "Full DPS Skills" })).toBeInstanceOf(HTMLElement);
  });
});
