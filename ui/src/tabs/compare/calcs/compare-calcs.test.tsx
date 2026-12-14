// Test bodies read as one sequence of user steps. Indexes and counts read clearer as literals.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The breakdown fixture mirrors the JSON of the backend, which has null for no colour or area.
/* oxlint-disable unicorn/no-null */

import type { CellBreakdown, IpcClient } from "../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { openComparedView } from "../test-helpers";
import { renderLoadedPoe1 } from "../../../testing/test-support";

const BUFF_BREAKDOWN: CellBreakdown = {
  label: "Aura/Buff Skills",
  parts: [
    {
      breakdown: { lines: [[{ color: null, text: "Blood Rage" }]], radius: null, tables: [] },
      label: null,
      mod_table: undefined,
      mods: [],
    },
  ],
};

async function openCalcsView(): Promise<void> {
  await openComparedView("Calcs");
}

function side(name: string): HTMLElement {
  return screen.getByRole("region", { name });
}

/** The name of the build of a side, as its header shows it. */
function sideLabel(name: string): string {
  return within(side(name)).getByRole("heading", { level: 3 }).textContent;
}

/** The row of the label `label` in the part `part`. */
function calcRow(part: HTMLElement, label: string): HTMLElement {
  const row = within(part).getByRole("rowheader", { name: label }).closest("tr");
  if (row === null) {
    throw new Error(`no row ${label}`);
  }
  return row;
}

/** Gives the calculations of the active build a breakdown of the skills of its buffs. */
function withBuffBreakdown(client: IpcClient): void {
  const inspect = client.inspectCalcs.bind(client);
  vi.spyOn(client, "inspectCalcs").mockImplementation(async (target, cell) => {
    const view = await inspect(target, cell);
    if (cell !== "SkillBuffs") {
      return view;
    }
    return { ...view, cell_breakdown: BUFF_BREAKDOWN };
  });
}

/** The buff line of the active build. */
async function ownBuffLine(): Promise<HTMLElement> {
  const [own] = await screen.findAllByRole("button", { name: /^Aura\/Buff Skills: /u });
  if (own === undefined) {
    throw new Error("no buff line");
  }
  return own;
}

describe("calcs comparison", () => {
  it("shows only the rows that differ, or all rows", async () => {
    await renderLoadedPoe1();
    await openCalcsView();
    const filter = await screen.findByLabelText<HTMLInputElement>("Show only differences");
    expect(filter.checked).toBe(true);
    await screen.findByText("No differences.");

    fireEvent.click(filter);
    const rows = await screen.findAllByRole("row");
    expect(rows.length).toBeGreaterThan(1);
    expect(screen.queryByText("No differences.")).toBeNull();
  });

  it("keeps a row with the same value whose breakdown differs", async () => {
    const client = await renderLoadedPoe1();
    const differences = vi.spyOn(client, "compareCalcsDifferences").mockResolvedValue(["Life"]);
    await openCalcsView();
    const life = await screen.findByRole("region", { name: "Life" });
    expect(within(life).getByRole("rowheader", { name: "Total" })).toBeInstanceOf(HTMLElement);
    // Each build starts at the socket group of its Calcs tab, not at a "Main Skill" entry.
    expect(differences).toHaveBeenLastCalledWith(0, { group_index: 0 }, { group_index: 0 });
  });

  it("shows the breakdown of a hovered row for both builds", async () => {
    await renderLoadedPoe1();
    await openCalcsView();
    fireEvent.click(await screen.findByLabelText("Show only differences"));
    const life = await screen.findByRole("region", { name: "Life" });
    // A hover anywhere on the row shows the breakdown, as upstream highlights the whole row.
    fireEvent.mouseEnter(calcRow(life, "Total"));
    const panel = await screen.findByRole("region", { name: "Stat Breakdown" });
    expect(within(panel).getByRole("heading", { name: "Total" })).toBeInstanceOf(HTMLElement);
    const names = ["Your build", "Compared build"].map((name) => `${sideLabel(name)}:`);
    await vi.waitFor(() => {
      expect(
        names.filter((name) => within(panel).queryAllByRole("heading", { name }).length === 0),
      ).toStrictEqual([]);
    });
    fireEvent.mouseLeave(calcRow(life, "Total"));
    expect(screen.queryByRole("region", { name: "Stat Breakdown" })).toBeNull();
  });

  it("does not pin a breakdown in PoE 1", async () => {
    await renderLoadedPoe1();
    await openCalcsView();
    fireEvent.click(await screen.findByLabelText("Show only differences"));
    const life = await screen.findByRole("region", { name: "Life" });
    fireEvent.click(calcRow(life, "Total"));
    expect(screen.queryByRole("region", { name: "Stat Breakdown" })).toBeNull();
  });

  it("lists the skill rows of each build with the labels and the order of upstream", async () => {
    await renderLoadedPoe1();
    await openCalcsView();
    const own = side("Your build");
    const labels = within(own)
      .getAllByRole("rowheader")
      .map((header) => header.textContent);
    expect([labels[0], labels[1], labels.at(-1)]).toStrictEqual([
      "Socket Group:",
      "Active Skill:",
      "Calc Mode:",
    ]);
    expect(within(own).queryByRole("option", { name: "Main Skill" })).toBeNull();
  });

  it("calculates each build with its own skill and mode", async () => {
    const client = await renderLoadedPoe1();
    const inspectPrimary = vi.spyOn(client, "inspectCalcs");
    const inspectCompared = vi.spyOn(client, "inspectComparedCalcs");
    await openCalcsView();
    const groups = within(side("Your build")).getByLabelText<HTMLSelectElement>("Socket Group");
    expect(groups.value).toBe("0");
    await vi.waitFor(() => {
      expect(inspectPrimary).toHaveBeenLastCalledWith({ group_index: 0 });
    });

    fireEvent.change(within(side("Compared build")).getByLabelText("Calc Mode"), {
      target: { value: "unbuffed" },
    });
    await vi.waitFor(() => {
      expect(inspectCompared.mock.lastCall?.slice(0, 2)).toStrictEqual([
        0,
        { group_index: 0, mode: "unbuffed" },
      ]);
    });
    expect(inspectPrimary).not.toHaveBeenCalledWith(expect.objectContaining({ mode: "unbuffed" }));
  });

  it("lists the buffs of each build and shows the skills of a hovered line", async () => {
    withBuffBreakdown(await renderLoadedPoe1());
    await openCalcsView();
    const own = await ownBuffLine();
    expect(screen.getAllByText(/^Combat Buffs: /u).length).toBeGreaterThan(0);
    fireEvent.mouseEnter(own);
    const panel = await screen.findByRole("region", { name: "Stat Breakdown" });
    expect(panel.textContent).toContain("Blood Rage");
    fireEvent.mouseLeave(own);
    expect(screen.queryByRole("region", { name: "Stat Breakdown" })).toBeNull();
  });
});
