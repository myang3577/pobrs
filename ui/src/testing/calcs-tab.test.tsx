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
  it("shows the rows of each section with colons and omits removed tables", async () => {
    await renderCalcs(POE1_XML);

    await expect(sectionRows("Skill Hit Damage")).resolves.toStrictEqual([
      "Average Damage:20,905.1",
      "Chance to Hit:100%",
      "Skill DPS:125,430.5",
    ]);
    await expect(sectionRows("Resists")).resolves.toStrictEqual([
      "Fire Resist:75%",
      "Chaos Resist:-30%",
    ]);
    expect(screen.queryByRole("region", { name: "Spirit" })).toBeNull();
    expect(screen.queryByRole("region", { name: "All Calculated Stats" })).toBeNull();
    expect(screen.queryByRole("table", { name: "Full DPS Skills" })).toBeNull();
  });

  it("shows the sections of PoE 2", async () => {
    await renderCalcs(POE2_XML);
    await expect(sectionRows("Spirit")).resolves.toStrictEqual(["Total:100"]);
  });

  it("shows column headers, colors, summaries, and collapsed parts", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const header = { color: "FIRE", text: "Fire:" };
    const part = {
      col_width: 95,
      collapsed: true,
      extra: [{ color: null, text: "50% x1.5" }],
      id: "Crits",
      label: "Crits",
    };
    const rows = [
      { cells: [{ id: null, text: [header] }], color: null, label: null },
      { cells: [{ id: null, text: [] }], color: "LIFE", label: "Total" },
    ];
    const sections = [{ group: 1, id: "Crit", sub_sections: [{ ...part, rows }], width: 1 }];
    const view = { ...stubInspection(build, 1), sections };
    renderBuild(build, async () => resolved(view));

    const section = await screen.findByRole("region", { name: "Crits" });
    const toggle = within(section).getByRole("button", { name: "Expand Crits" });
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    expect(within(section).getByRole("heading", { name: "Crits:" })).toBeInstanceOf(HTMLElement);
    expect(within(section).getByText("50% x1.5")).toBeInstanceOf(HTMLElement);

    fireEvent.click(toggle);
    expect(within(section).getByText("Fire:").dataset["tone"]).toBe("fire");
    expect(within(section).getByText("Total:").dataset["tone"]).toBe("life");
  });

  it("shows no sections without a build", () => {
    renderBuild();
    expect(screen.queryByRole("region", { name: "Skill Hit Damage" })).toBeNull();
    expect(screen.getByLabelText("Search")).toBeInstanceOf(HTMLInputElement);
  });
});

/** Renders the Calcs tab with a cell breakdown opened by clicking a cell. */
async function openCellBreakdown(
  build: BuildView,
  parts: readonly CellBreakdownPart[],
): Promise<HTMLElement> {
  const view = { ...stubInspection(build, 1), cell_breakdown: { label: "Total", parts } };
  renderBuild(build, async () => resolved(view));
  const cell = await screen.findByRole("button", { name: "Total: 4,210" });
  fireEvent.click(cell);
  return screen.findByRole("region", { name: "Stat Breakdown" });
}

describe("calcs tab cells", () => {
  it("previews on hover, pins on click, and dismisses on second click or outside click", async () => {
    await renderCalcs(POE1_XML);
    const cell = await screen.findByRole("button", { name: "Total: 4,210" });

    // Hover preview
    fireEvent.mouseEnter(cell);
    const preview = await screen.findByRole("region", { name: "Stat Breakdown" });
    expect([
      preview.dataset["pinned"],
      preview.textContent?.includes("Heart of the Warrior"),
      within(preview).queryByRole("button", { name: "Close stat breakdown" }),
    ]).toStrictEqual(["false", true, null]);
    fireEvent.mouseLeave(cell);
    expect(screen.queryByRole("region", { name: "Stat Breakdown" })).toBeNull();

    // Click to pin
    fireEvent.click(cell);
    const pinned = await screen.findByRole("region", { name: "Stat Breakdown" });
    expect([pinned.dataset["pinned"], cell.getAttribute("aria-pressed")]).toStrictEqual([
      "true",
      "true",
    ]);

    // Second click dismisses
    fireEvent.click(cell);
    expect(screen.queryByRole("region", { name: "Stat Breakdown" })).toBeNull();

    // Outside click dismisses
    fireEvent.click(cell);
    await screen.findByRole("region", { name: "Stat Breakdown" });
    fireEvent.mouseDown(document.body);
    expect(screen.queryByRole("region", { name: "Stat Breakdown" })).toBeNull();
  });

  it("renders upstream modifier table columns without synthetic Modifiers heading", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const parts: readonly CellBreakdownPart[] = [
      {
        breakdown: undefined,
        label: null,
        mod_table: {
          columns: [
            { label: "Value", right: false },
            { label: "Skill types", right: false },
            { label: "Source", right: false },
            { label: "Source Name", right: false },
          ],
          footer: null,
          label: "Player modifiers",
          rows: [
            [
              { spans: [{ color: null, text: "20% increased" }] },
              { spans: [{ color: null, text: "Attack" }] },
              {
                spans: [{ color: null, text: "Tree" }],
                tooltip: { kind: "lines", lines: ["Total from Tree:", "20% increased"] },
              },
              { spans: [{ color: null, text: "Might" }] },
            ],
          ],
        },
        mods: [],
      },
    ];
    const panel = within(await openCellBreakdown(build, parts));
    expect(panel.getByRole("heading", { name: "Player modifiers:" })).toBeInstanceOf(HTMLElement);
    expect(panel.getByText("20% increased")).toBeInstanceOf(HTMLElement);
    expect(panel.getByText("Attack")).toBeInstanceOf(HTMLElement);
    expect(panel.getByText("Might")).toBeInstanceOf(HTMLElement);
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
          columns: [
            { label: "Str", right: true },
            { label: "Empty", right: false },
            { label: "Source", right: false },
          ],
          footer: null,
          label: "Requirements",
          rows: [
            [
              { spans: [{ color: null, text: "72" }] },
              { spans: [] },
              { spans: [{ color: "LIFE", text: "Gem" }] },
            ],
          ],
        },
      ],
    };
    const panel = within(await openCellBreakdown(build, [{ breakdown, label: null, mods: [] }]));
    expect({
      baseTone: panel.getByText("(base)").dataset["tone"],
      emptyCol: panel.queryByRole("columnheader", { name: "Empty" }),
      gemCell: panel.getByRole("cell", { name: "Gem" }).textContent,
      heading: panel.getByRole("heading", { name: "Requirements:" }).textContent,
      numAlign: panel.getByRole("cell", { name: "72" }).dataset["align"],
      totalText: panel.getByText("= 4747").textContent,
    }).toStrictEqual({
      baseTone: "disabled",
      emptyCol: null,
      gemCell: "Gem",
      heading: "Requirements:",
      numAlign: "right",
      totalText: "= 4747",
    });
    expect(panel.getByRole("img", { name: "Area of 2.4 metres" })).toBeInstanceOf(SVGElement);
  });
});

describe("calcs tab options", () => {
  it("calculates the selected mode", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const inspectCalcs = vi.fn<Inspect>().mockResolvedValue(stubInspection(build, 1));
    renderBuild(build, inspectCalcs);

    const mode = screen.getByLabelText<HTMLSelectElement>("Calculation Mode");
    expect([...mode.options].map((option) => option.textContent)).toStrictEqual([
      "Unbuffed",
      "Buffed",
      "In Combat",
      "Effective DPS",
    ]);
    expect(mode.value).toBe("effective");
    fireEvent.change(mode, { target: { value: "unbuffed" } });
    await vi.waitFor(() => {
      expect(inspectCalcs).toHaveBeenLastCalledWith({ group_index: 0, mode: "unbuffed" });
    });
  });

  it("shows the minion of a skill that has one", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const view = { ...stubInspection(build, 1), has_minion: true };
    const inspectCalcs = vi.fn<Inspect>().mockResolvedValue(view);
    renderBuild(build, inspectCalcs);

    fireEvent.click(await screen.findByLabelText("Show Minion Stats"));
    await vi.waitFor(() => {
      expect(inspectCalcs).toHaveBeenLastCalledWith({ group_index: 0, show_minion: true });
    });
  });
});
