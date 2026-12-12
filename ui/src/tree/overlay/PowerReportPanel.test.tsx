// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Node IDs, deltas, and points read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Each test renders once, so inline prop objects cost nothing.

import type { NodePowerResult, TreeNodeView } from "../../backend/types";
import type { PowerReportSort, PowerReportState } from "./power-report";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { formatGain, formatSignedDelta, powerReportRows, relativeGain } from "./power-report";
import { openTab, renderLoadedPoe1 } from "../../testing/test-support";
import { PowerReportPanel } from "./PowerReportPanel";

function makeNode(id: number, name: string, kind: TreeNodeView["kind"]): TreeNodeView {
  return {
    ascendancy: false,
    ascendancy_name: null,
    granted_skills: [],
    id,
    kind,
    mastery_effects: [],
    name,
    stats: [],
    threshold_attributes: [],
    unsupported_lines: [],
    x: id * 10,
    y: id * 20,
  };
}

const FAR = makeNode(1, "Far Notable", "notable");
const NODES = [
  FAR,
  makeNode(2, "Near Keystone", "keystone"),
  makeNode(3, "Cheap Notable", "notable"),
  makeNode(4, "Loss", "notable"),
];
const NODE_BY_ID = new Map(NODES.map((node) => [node.id, node]));

const RESULT: NodePowerResult = {
  baseline_value: 200,
  entries: [
    { delta: 40, node_id: 1, points: 4 },
    { delta: 30, node_id: 2, points: 1 },
    { delta: 20, node_id: 3, points: 2 },
    { delta: -10, node_id: 4, points: 1 },
    { delta: 99, node_id: 99, points: 1 },
  ],
  max_abs_delta: 40,
  stat: "life",
};

function order(sort: PowerReportSort): number[] {
  return powerReportRows(RESULT, NODE_BY_ID, sort).map((row) => row.node.id);
}

/** A report of `RESULT` with mock actions. */
function reportState(overrides: Partial<PowerReportState>): PowerReportState {
  return {
    error: "",
    focusedId: undefined,
    loading: false,
    nodeById: NODE_BY_ID,
    onClose: vi.fn<() => void>(),
    onHover: vi.fn<(nodeId: number) => void>(),
    onHoverEnd: vi.fn<() => void>(),
    onSelect: vi.fn<(node: TreeNodeView) => void>(),
    result: RESULT,
    stat: "life",
    ...overrides,
  };
}

function cellTexts(): (string | null)[][] {
  return screen.getAllByRole("row").map((row) =>
    within(row)
      .queryAllByRole("cell")
      .map((cell) => cell.textContent),
  );
}

describe("power report rows", () => {
  it("ranks positive candidates by delta per point, total delta, or points", () => {
    // Equal deltas per point fall back to the larger total delta.
    expect(order("per_point")).toStrictEqual([2, 1, 3]);
    expect(order("total")).toStrictEqual([1, 2, 3]);
    expect(order("points")).toStrictEqual([2, 3, 1]);
    expect(powerReportRows(undefined, NODE_BY_ID, "total")).toStrictEqual([]);
  });

  it("derives the delta per point and the gain over the baseline", () => {
    const [far] = powerReportRows(RESULT, NODE_BY_ID, "total");
    const [noBaseline] = powerReportRows({ ...RESULT, baseline_value: 0 }, NODE_BY_ID, "total");

    expect([far?.perPoint, far?.relative, formatGain(far?.relative)]).toStrictEqual([
      10,
      0.2,
      "+20.0%",
    ]);
    expect(noBaseline?.relative).toBeUndefined();
    expect(formatGain(noBaseline?.relative)).toBe("—");
    expect(relativeGain(1e10, 1e-320)).toBeUndefined();
    expect([formatGain(-0.0004), formatSignedDelta(-0.04)]).toStrictEqual(["0.0%", "0"]);
  });
});

describe(PowerReportPanel, () => {
  it("lists the ranked candidates with badges, deltas, and gains", () => {
    render(<PowerReportPanel report={reportState({})} />);

    expect(cellTexts()).toStrictEqual([
      [],
      ["Near KeystoneKeystone", "1", "+30", "+30", "+15.0%"],
      ["Far NotableNotable", "4", "+40", "+10", "+20.0%"],
      ["Cheap NotableNotable", "2", "+20", "+10", "+10.0%"],
    ]);
    expect(screen.getByText("Life")).toBeInstanceOf(HTMLElement);
  });

  it("re-sorts, previews, selects, and closes", () => {
    const actions = {
      onClose: vi.fn<() => void>(),
      onHover: vi.fn<(nodeId: number) => void>(),
      onHoverEnd: vi.fn<() => void>(),
      onSelect: vi.fn<(node: TreeNodeView) => void>(),
    };
    render(<PowerReportPanel report={reportState({ ...actions, focusedId: 1 })} />);

    fireEvent.change(screen.getByLabelText("Sort by"), { target: { value: "total" } });
    const far = screen.getByRole("button", { name: "Far Notable" });
    fireEvent.mouseEnter(far);
    fireEvent.mouseLeave(far);
    fireEvent.click(far);
    fireEvent.click(screen.getByRole("button", { name: "Close power report" }));

    expect(cellTexts()[1]?.[0]).toBe("Far NotableNotable");
    expect(far.closest("tr")?.getAttribute("aria-current")).toBe("true");
    expect([
      actions.onHover.mock.calls,
      actions.onHoverEnd.mock.calls.length,
      actions.onSelect.mock.calls,
      actions.onClose.mock.calls.length,
    ]).toStrictEqual([[[1]], 1, [[FAR]], 1]);
  });

  it("explains a report without a stat, while it loads, after it failed, or without a gain", () => {
    const idle = { result: undefined, stat: undefined };
    const { rerender } = render(<PowerReportPanel report={reportState(idle)} />);
    const texts = [screen.getByRole("complementary").textContent];
    rerender(<PowerReportPanel report={reportState({ loading: true, result: undefined })} />);
    texts.push(screen.getByRole("status").textContent);
    rerender(<PowerReportPanel report={reportState({ error: "boom", result: undefined })} />);
    texts.push(screen.getByRole("alert").textContent);
    const losses = { ...RESULT, entries: [{ delta: -1, node_id: 4, points: 1 }] };
    rerender(<PowerReportPanel report={reportState({ result: losses })} />);

    expect(texts).toStrictEqual([
      expect.stringContaining("Select a power stat to rank the candidates."),
      "Ranking candidates…",
      "Power report failed: boom",
    ]);
    expect(screen.getByText("No reachable candidate raises this stat.")).toBeInstanceOf(
      HTMLElement,
    );
  });
});

describe("power report in the app", () => {
  it("opens from the toolbar, focuses a clicked candidate, and closes", async () => {
    await renderLoadedPoe1();
    openTab("Tree");
    fireEvent.change(await screen.findByLabelText("Power"), { target: { value: "life" } });
    const toggle = screen.getByRole("button", { name: "Power Report" });
    fireEvent.click(toggle);

    const report = await screen.findByRole("complementary", { name: "Power report" });
    const button = await within(report).findByRole("button", { name: "keystone 6" });
    fireEvent.click(button);
    const focused = button.closest("tr")?.getAttribute("aria-current");
    fireEvent.click(within(report).getByRole("button", { name: "Close power report" }));

    expect(focused).toBe("true");
    expect(screen.queryByRole("complementary", { name: "Power report" })).toBeNull();
    expect(toggle.getAttribute("aria-pressed")).toBe("false");
  });
});
