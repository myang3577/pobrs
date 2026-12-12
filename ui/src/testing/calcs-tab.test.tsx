// Test bodies read as one sequence of user steps, and stat values read clearer as literals.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// The IPC types have null for an absent value.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, and test helpers use standard Testing Library types.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BuildView,
  CalcsInspectView,
  CalcsSkillTarget,
  CellBreakdownPart,
} from "../backend/types";
import {
  CalcsTabHarness,
  POE1_XML,
  POE2_XML,
  evaluatedBuild,
  inspectorStatNames,
  stubInspection,
} from "./test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { createElement } from "react";

const INITIAL_REVISION = 0;

type Inspect = (target: CalcsSkillTarget, cell?: string) => Promise<CalcsInspectView>;

async function noBreakdown(): Promise<undefined> {
  await Promise.resolve();
}

function renderBuild(build?: BuildView, inspectCalcs?: Inspect): void {
  render(
    createElement(CalcsTabHarness, {
      build,
      buildRevision: INITIAL_REVISION,
      getStatBreakdown: noBreakdown,
      ...(inspectCalcs !== undefined && { inspectCalcs }),
    }),
  );
}

async function renderCalcs(xml: string): Promise<void> {
  renderBuild(await evaluatedBuild(xml));
}

/** The text of each row of a section. */
async function sectionRows(name: string): Promise<(string | null)[]> {
  const section = within(await screen.findByRole("region", { name }));
  return section.getAllByRole("row").map((row) => row.textContent);
}

async function resolved(view: CalcsInspectView): Promise<CalcsInspectView> {
  await Promise.resolve();
  return view;
}

describe("calcs tab sections", () => {
  it("shows the rows of each section", async () => {
    await renderCalcs(POE1_XML);

    await expect(sectionRows("Skill Hit Damage")).resolves.toStrictEqual([
      "Average Damage20,905.1",
      "Chance to Hit100%",
      "Skill DPS125,430.5",
    ]);
    await expect(sectionRows("Resists")).resolves.toStrictEqual([
      "Fire Resist75%",
      "Chaos Resist-30%",
    ]);
    expect(screen.queryByRole("region", { name: "Spirit" })).toBeNull();
  });

  it("shows the sections of PoE 2", async () => {
    await renderCalcs(POE2_XML);
    await expect(sectionRows("Spirit")).resolves.toStrictEqual(["Total100"]);
  });

  it("shows column headers, colors, summaries, and collapsed parts", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const header = { color: "FIRE", text: "Fire:" };
    const part = {
      collapsed: true,
      extra: [{ color: null, text: "50% x1.5" }],
      id: "Crits",
      label: "Crits",
    };
    const rows = [
      { cells: [{ id: null, text: [header] }], color: null, label: null },
      { cells: [{ id: null, text: [] }], color: "LIFE", label: "Total" },
    ];
    const sections = [{ id: "Crit", sub_sections: [{ ...part, rows }], width: 1 }];
    const view = { ...stubInspection(build, 1), sections };
    renderBuild(build, async () => resolved(view));

    const section = await screen.findByRole("region", { name: "Crits" });
    expect(section.querySelector("details")?.open).toBe(false);
    expect(section.querySelector("summary")?.textContent).toBe("Crits 50% x1.5");
    expect(within(section).getByText("Fire:").dataset["tone"]).toBe("fire");
    expect(within(section).getByText("Total").dataset["tone"]).toBe("life");
  });

  it("shows no sections without a build", () => {
    renderBuild();
    expect(screen.queryByRole("region", { name: "Skill Hit Damage" })).toBeNull();
    expect(screen.getByText("0 rows")).toBeInstanceOf(HTMLElement);
  });
});

/** Renders the Calcs tab with the open cell breakdown `parts`, and gives the panel. */
async function openCellBreakdown(
  build: BuildView,
  parts: readonly CellBreakdownPart[],
): Promise<HTMLElement> {
  const view = { ...stubInspection(build, 1), cell_breakdown: { label: "Total", parts } };
  renderBuild(build, async () => resolved(view));
  return screen.findByRole("region", { name: "Stat Breakdown" });
}

describe("calcs tab cells", () => {
  it("opens and closes the breakdown of a cell", async () => {
    await renderCalcs(POE1_XML);
    const cell = await screen.findByRole("button", { name: "Total: 4,210" });
    fireEvent.click(cell);

    const panel = await screen.findByRole("region", { name: "Stat Breakdown" });
    expect(panel.textContent).toContain("Tree:Heart of the Warrior");
    expect(cell.getAttribute("aria-pressed")).toBe("true");

    fireEvent.click(within(panel).getByRole("button", { name: "Close stat breakdown" }));
    expect(screen.queryByRole("region", { name: "Stat Breakdown" })).toBeNull();
  });

  it("lists the modifiers of a cell", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const mod = {
      mod_name: "Damage",
      mod_type: "INC",
      primary: false,
      source: "Tree:Might",
      value: 20,
    } as const;
    const parts = [{ breakdown: undefined, label: "Player modifiers", mods: [mod] }];
    const panel = within(await openCellBreakdown(build, parts));
    expect(panel.getByRole("heading", { name: "Player modifiers" })).toBeInstanceOf(HTMLElement);
    expect(panel.getByText("Tree:Might")).toBeInstanceOf(HTMLElement);
  });

  it("shows the lines and tables of upstream's breakdown of a cell", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const breakdown = {
      lines: [
        [
          { color: null, text: "2064 " },
          { color: "DISABLED", text: "(base)" },
        ],
        [{ color: null, text: "= 4747" }],
      ],
      radius: 24,
      tables: [
        {
          columns: ["Str", "Source"],
          footer: null,
          label: "Requirements",
          rows: [[[{ color: null, text: "72" }], [{ color: "LIFE", text: "Gem" }]]],
        },
      ],
    };
    const panel = within(await openCellBreakdown(build, [{ breakdown, label: null, mods: [] }]));
    expect(panel.getByText("(base)").dataset["tone"]).toBe("disabled");
    expect(panel.getByText("= 4747")).toBeInstanceOf(HTMLElement);
    expect(panel.getByRole("heading", { name: "Requirements:" })).toBeInstanceOf(HTMLElement);
    expect(panel.getByRole("cell", { name: "Gem" })).toBeInstanceOf(HTMLElement);
    expect(panel.getByRole("img", { name: "Area of 2.4 metres" })).toBeInstanceOf(SVGElement);
  });

  it("has one open breakdown at a time", async () => {
    await renderCalcs(POE1_XML);
    const cell = await screen.findByRole("button", { name: "Total: 4,210" });
    fireEvent.click(cell);
    await screen.findByRole("region", { name: "Stat Breakdown" });

    const inspector = within(screen.getByRole("region", { name: "All Calculated Stats" }));
    fireEvent.click(inspector.getByRole("button", { name: "Armour" }));
    await vi.waitFor(() => {
      expect(screen.getAllByRole("region", { name: "Stat Breakdown" })).toHaveLength(1);
    });
    expect(screen.getByRole("heading", { name: "Armour" })).toBeInstanceOf(HTMLElement);
  });
});

describe("calcs tab options", () => {
  it("calculates the selected mode", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const inspectCalcs = vi.fn<Inspect>().mockResolvedValue(stubInspection(build, 1));
    renderBuild(build, inspectCalcs);

    const mode = screen.getByLabelText<HTMLSelectElement>("Calculation mode");
    expect([...mode.options].map((option) => option.textContent)).toStrictEqual([
      "Unbuffed",
      "Buffed",
      "In Combat",
      "Effective DPS",
    ]);
    expect(mode.value).toBe("effective");
    fireEvent.change(mode, { target: { value: "unbuffed" } });
    await vi.waitFor(() => {
      expect(inspectCalcs).toHaveBeenLastCalledWith({ mode: "unbuffed" });
    });
  });

  it("shows the minion of a skill that has one", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const view = { ...stubInspection(build, 1), has_minion: true };
    const inspectCalcs = vi.fn<Inspect>().mockResolvedValue(view);
    renderBuild(build, inspectCalcs);

    fireEvent.click(await screen.findByLabelText("Show minion stats"));
    await vi.waitFor(() => {
      expect(inspectCalcs).toHaveBeenLastCalledWith({ show_minion: true });
    });
  });
});

describe("calcs tab stat inspector", () => {
  it("filters the stats by name", async () => {
    await renderCalcs(POE1_XML);
    const inspector = within(screen.getByRole("region", { name: "All Calculated Stats" }));

    fireEvent.change(inspector.getByLabelText("Search stats"), { target: { value: "overcap" } });
    expect(inspector.getByText("FireResistOverCap")).toBeInstanceOf(HTMLElement);
    expect(inspector.queryByText("TotalDPS")).toBeNull();
    expect(inspector.getByText("1 rows")).toBeInstanceOf(HTMLElement);
  });

  it("searches all calculated stats case-insensitively with formatted values", async () => {
    await renderCalcs(POE1_XML);
    const inspector = within(screen.getByRole("region", { name: "All Calculated Stats" }));
    const search = inspector.getByLabelText("Search stats");

    expect(inspectorStatNames()).toStrictEqual(
      inspectorStatNames().toSorted((left, right) => left.localeCompare(right)),
    );
    fireEvent.change(search, { target: { value: "TOTALehp" } });
    expect(inspector.getByText("TotalEHP").closest("tr")?.textContent).toContain("31,250");
    expect(inspectorStatNames()).toStrictEqual(["TotalEHP"]);

    fireEvent.change(search, { target: { value: "no-such-stat" } });
    expect(inspector.getByText("0 rows")).toBeInstanceOf(HTMLElement);
  });
});
