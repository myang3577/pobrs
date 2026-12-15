// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Node IDs and powers read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Each test renders once, so inline prop objects cost nothing.

import { FAR, NODE_BY_ID, REPORT_RESULT, powerEntry } from "./report-fixtures";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import { PowerReportPanel } from "./PowerReportPanel";
import type { PowerReportState } from "./power-report";
import type { TreeNodeView } from "../../../backend/types";

/** A report of `REPORT_RESULT` with mock actions. */
function reportState(overrides: Partial<PowerReportState>): PowerReportState {
  return {
    error: "",
    focusedId: undefined,
    label: "Life",
    loading: false,
    nodeById: NODE_BY_ID,
    onHover: vi.fn<(nodeId: number) => void>(),
    onHoverEnd: vi.fn<() => void>(),
    onSelect: vi.fn<(node: TreeNodeView) => void>(),
    result: REPORT_RESULT,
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

function headers(): (string | null)[] {
  return screen.getAllByRole("columnheader").map((cell) => cell.textContent);
}

describe(PowerReportPanel, () => {
  it("lists the type, name, power, points, and power per point of each node", () => {
    render(<PowerReportPanel report={reportState({})} />);

    expect(headers()).toStrictEqual(["Type", "Node Name", "Life", "Points", "Per Point"]);
    expect(cellTexts()).toStrictEqual([
      [],
      ["Notable", "Far Notable", "40", "4", "10"],
      ["Keystone", "Near Keystone", "30", "1", "30"],
      ["Mastery", "Life Mastery: +50 to maximum Life / 10% increased Life", "25", "2", "12.5"],
      ["Normal", "Small", "20", "Anoint", "10"],
    ]);
    expect(screen.getByText("Click to focus node on tree")).toBeInstanceOf(HTMLElement);
    expect(screen.getAllByRole("cell")[2]?.className).toBe("power-positive");
  });

  it("has the label and the list controls of upstream, without a title or a close button", () => {
    render(<PowerReportPanel report={reportState({ result: undefined })} />);

    const header = screen.getByRole("complementary").querySelector("header");
    expect([
      header?.firstElementChild?.textContent,
      header?.lastElementChild?.className,
    ]).toStrictEqual(["Building Tree...", "power-report-controls"]);
    expect(headers()).toStrictEqual(["Type", "Node Name", "Life", "Points", "Per Point"]);
    expect(screen.queryAllByRole("button", { name: /close/iu })).toStrictEqual([]);
  });

  it("filters the allocated nodes, hides the masteries, and sorts by a column", () => {
    render(<PowerReportPanel report={reportState({})} />);

    fireEvent.click(screen.getByLabelText("Show Masteries:"));
    const withoutMasteries = cellTexts().length;
    fireEvent.click(screen.getByRole("button", { name: "Points" }));
    const byPoints = cellTexts().map((row) => row[1]);
    fireEvent.change(screen.getByLabelText("Power report filter"), {
      target: { value: "allocated" },
    });

    expect(withoutMasteries).toBe(4);
    expect(byPoints).toStrictEqual([undefined, "Near Keystone", "Far Notable", "Small"]);
    expect(cellTexts()).toStrictEqual([[], ["Notable", "Taken", "-10", "2", "-15"]]);
    expect(screen.getAllByRole("cell")[2]?.className).toBe("power-negative");
  });

  it("previews and selects", () => {
    const actions = {
      onHover: vi.fn<(nodeId: number) => void>(),
      onHoverEnd: vi.fn<() => void>(),
      onSelect: vi.fn<(node: TreeNodeView) => void>(),
    };
    render(<PowerReportPanel report={reportState({ ...actions, focusedId: 1 })} />);

    const far = screen.getByRole("button", { name: "Far Notable" });
    fireEvent.mouseEnter(far);
    fireEvent.mouseLeave(far);
    fireEvent.click(far);

    expect(far.closest("tr")?.getAttribute("aria-current")).toBe("true");
    expect([
      actions.onHover.mock.calls,
      actions.onHoverEnd.mock.calls.length,
      actions.onSelect.mock.calls,
    ]).toStrictEqual([[[1]], 1, [[FAR]]]);
  });

  it("lists the cluster notables with Show Unallocated & Clusters, without a path to preview", () => {
    const onHover = vi.fn<(nodeId: number) => void>();
    render(<PowerReportPanel report={reportState({ onHover })} />);

    fireEvent.change(screen.getByLabelText("Power report filter"), {
      target: { value: "unallocated_clusters" },
    });
    const fettle = screen.getByText("Fettle");
    fireEvent.mouseEnter(fettle);
    fireEvent.click(fettle);

    expect(cellTexts()[2]).toStrictEqual(["Notable", "Fettle", "35", "Cluster", "--"]);
    expect([fettle.title, fettle.closest("tr")?.getAttribute("aria-current")]).toStrictEqual([
      "+35 to maximum Life",
      "false",
    ]);
    expect(onHover).not.toHaveBeenCalled();
  });

  it("explains a report that is not supported, loading, or failed", () => {
    const texts: (string | null)[] = [];
    const offence = {
      ...REPORT_RESULT,
      entries: [powerEntry(1, 0.5, { defence: 0.1 })],
      request: { ...REPORT_RESULT.request, metric: { kind: "offence_defence" } as const },
    };
    const { rerender } = render(
      <PowerReportPanel report={reportState({ label: "Offence/Defence", result: offence })} />,
    );
    texts.push(screen.getByRole("complementary").textContent);
    rerender(<PowerReportPanel report={reportState({ loading: true, result: undefined })} />);
    texts.push(screen.getByRole("status").textContent);
    rerender(<PowerReportPanel report={reportState({ error: "boom", result: undefined })} />);
    texts.push(screen.getByRole("alert").textContent);

    expect(texts).toStrictEqual([
      expect.stringContaining(
        '"Offence/Defence" not supported.  Select a specific stat from the dropdown.',
      ),
      "Building Power Report...",
      "Power report failed: boom",
    ]);
  });
});

describe("power report in the app", () => {
  it("opens from the toolbar under the bar, focuses a clicked node, and hides", async () => {
    await renderLoadedPoe1();
    openTab("Tree");
    fireEvent.click(await screen.findByLabelText("Show Node Power:"));
    fireEvent.change(await screen.findByLabelText("Node power stat"), {
      target: { value: "Life" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Show Power Report" }));

    const report = await screen.findByRole("complementary", { name: "Power report" });
    const button = await within(report).findByRole("button", { name: "keystone 6" });
    fireEvent.click(button);
    const focused = button.closest("tr")?.getAttribute("aria-current");
    const afterBar = report.previousElementSibling?.className;
    fireEvent.click(screen.getByRole("button", { name: "Hide Power Report" }));

    expect([focused, afterBar]).toStrictEqual(["true", "tree-toolbar"]);
    expect(screen.queryByRole("complementary", { name: "Power report" })).toBeNull();
    expect(screen.getByRole("button", { name: "Show Power Report" })).toBeInstanceOf(HTMLElement);
  });
});
