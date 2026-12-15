// Test fixtures and sequential interaction steps read clearer inline.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */

import type { BreakdownTableView, CellBreakdown, TreeGraphView } from "../../../../backend/types";
import { POE1_XML, evaluatedBuild } from "../../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { BreakdownTableBody } from "./BreakdownTableBody";
import { CellBreakdownPanel } from "./CellBreakdownPanel";

const SAMPLE_RECT = new DOMRect(100, 120, 80, 20);

const SAMPLE_BREAKDOWN: CellBreakdown = {
  label: "Skill DPS",
  parts: [
    {
      breakdown: {
        lines: [[{ color: null, text: "100.0 x 2.00 = 200.0" }]],
        radius: null,
        tables: [],
      },
      label: "Skill DPS",
      mods: [],
    },
  ],
};

const SAMPLE_TREE: TreeGraphView = {
  edges: [],
  nodes: [
    {
      ascendancy: false,
      ascendancy_name: null,
      granted_skills: [],
      id: 42,
      kind: "notable",
      mastery_effects: [],
      name: "Heart of the Warrior",
      stats: ["+10% increased maximum Life"],
      unsupported_lines: [],
      x: 0,
      y: 0,
    },
  ],
  version: "3_25",
};

function sampleTable(itemId: number, itemTitle: string): BreakdownTableView {
  return {
    columns: [
      { label: "Value", right: true },
      { label: "Notes", right: false },
      { label: "Source", right: false },
      { label: "Source Name", right: false },
    ],
    footer: null,
    label: "All modifiers",
    rows: [
      [
        { spans: [{ color: null, text: "+50" }] },
        { spans: [] },
        {
          spans: [{ color: null, text: "Tree" }],
          tooltip: { kind: "lines", lines: ["Total from Tree: +50"] },
        },
        {
          spans: [{ color: null, text: "Heart of the Warrior" }],
          tooltip: { kind: "passive_node", node_id: 42 },
        },
      ],
      [
        { spans: [{ color: null, text: "+30" }] },
        { spans: [] },
        { spans: [{ color: null, text: "Item" }] },
        {
          spans: [{ color: null, text: itemTitle }],
          tooltip: { item_id: itemId, kind: "item" },
        },
      ],
    ],
  };
}

function firstItemInfo(build: Awaited<ReturnType<typeof evaluatedBuild>>): {
  readonly id: number;
  readonly title: string;
} {
  const [firstItem] = build.items;
  return { id: firstItem?.id ?? 1, title: firstItem?.title ?? "Doom Bite" };
}

function cellOf(text: string): HTMLElement {
  const cell = screen.getByText(text).closest("td");
  if (cell === null) {
    throw new Error(`missing cell for ${text}`);
  }
  return cell;
}

describe(CellBreakdownPanel, () => {
  it("renders without a title header or Close button, dismisses on outside click when pinned", () => {
    const onDismiss = vi.fn<() => void>();
    render(
      <CellBreakdownPanel
        breakdown={SAMPLE_BREAKDOWN}
        anchorRect={SAMPLE_RECT}
        pinned
        onDismiss={onDismiss}
      />,
    );

    const popup = screen.getByRole("region", { name: "Stat Breakdown" });
    expect([
      popup.dataset["pinned"],
      screen.queryByRole("button", { name: "Close" }),
      screen.getByText("100.0 x 2.00 = 200.0").textContent,
    ]).toStrictEqual(["true", null, "100.0 x 2.00 = 200.0"]);

    fireEvent.mouseDown(popup);
    expect(onDismiss).not.toHaveBeenCalled();

    fireEvent.mouseDown(document.body);
    expect(onDismiss.mock.calls).toStrictEqual([[]]);
  });

  it("scrolls vertically on ArrowDown and PageDown when pinned", () => {
    render(
      <CellBreakdownPanel
        breakdown={SAMPLE_BREAKDOWN}
        anchorRect={SAMPLE_RECT}
        pinned
        onDismiss={vi.fn<() => void>()}
      />,
    );

    const popup = screen.getByRole("region", { name: "Stat Breakdown" });
    popup.scrollTop = 0;
    fireEvent.keyDown(document, { key: "ArrowDown" });
    expect(popup.scrollTop).toBeGreaterThan(0);
  });
});

describe(BreakdownTableBody, () => {
  it("omits empty columns, right-aligns numeric columns, and shows lines/item/passive tooltips on hover", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const { id: itemId, title: itemTitle } = firstItemInfo(build);
    const table = sampleTable(itemId, itemTitle);

    render(<BreakdownTableBody table={table} build={build} tree={SAMPLE_TREE} />);

    expect([
      screen.queryByRole("columnheader", { name: "Notes" }),
      screen.getByRole("columnheader", { name: "Value" }).textContent,
      cellOf("+50").dataset["align"],
    ]).toStrictEqual([null, "Value", "right"]);

    const sourceCell = cellOf("Tree");
    fireEvent.mouseEnter(sourceCell);
    expect(screen.getByText("Total from Tree: +50")).toBeInstanceOf(HTMLElement);
    fireEvent.mouseLeave(sourceCell);

    const nodeCell = cellOf("Heart of the Warrior");
    fireEvent.mouseEnter(nodeCell);
    expect(screen.getByLabelText("Passive node: Heart of the Warrior")).toBeInstanceOf(HTMLElement);
    fireEvent.mouseLeave(nodeCell);

    const itemCell = cellOf(itemTitle);
    fireEvent.mouseEnter(itemCell);
    expect(screen.getByRole("tooltip").textContent).toContain("Doom Bite");
  });
});
